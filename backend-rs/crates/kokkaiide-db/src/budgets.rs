//! 財務省 予算書データベース (`mof_budgets`) query & ministry rollup module.

use kokkaiide_models::{
    AppError, AppResult, BudgetItem, BudgetListResponse, BudgetMinistrySummary,
};
use sqlx::{PgPool, Postgres, QueryBuilder, Row};

use crate::text_utils::prepare_pgroonga_query;

#[derive(Debug, Clone, Default)]
pub struct BudgetListQuery {
    pub fiscal_year: Option<i32>,
    pub budget_type: Option<String>,
    pub account_type: Option<String>,
    pub ministry: Option<String>,
    pub q: Option<String>,
    pub limit: i64,
    pub offset: i64,
}

pub async fn list_budgets(pool: &PgPool, q: &BudgetListQuery) -> AppResult<BudgetListResponse> {
    let limit = q.limit.clamp(1, 500);
    let offset = q.offset.max(0);

    let available_years: Vec<i32> = sqlx::query_scalar(
        "SELECT DISTINCT fiscal_year FROM mof_budgets ORDER BY fiscal_year DESC",
    )
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    let budget_types: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT budget_type FROM mof_budgets WHERE budget_type <> '' ORDER BY budget_type ASC",
    )
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    let account_types: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT account_type FROM mof_budgets WHERE account_type <> '' ORDER BY account_type ASC",
    )
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    let eff_fy = q.fiscal_year.or_else(|| available_years.first().copied());
    let eff_budget_type = q
        .budget_type
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let eff_account_type = q
        .account_type
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let eff_ministry = q
        .ministry
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let pgr_q = q
        .q
        .as_deref()
        .map(prepare_pgroonga_query)
        .filter(|s| !s.is_empty());

    match list_budgets_inner(
        pool,
        eff_fy,
        &available_years,
        &budget_types,
        &account_types,
        eff_budget_type,
        eff_account_type,
        eff_ministry,
        pgr_q.as_deref(),
        limit,
        offset,
        true,
    )
    .await
    {
        Ok(res) => Ok(res),
        Err(_) if pgr_q.is_some() => {
            list_budgets_inner(
                pool,
                eff_fy,
                &available_years,
                &budget_types,
                &account_types,
                eff_budget_type,
                eff_account_type,
                eff_ministry,
                pgr_q.as_deref(),
                limit,
                offset,
                false,
            )
            .await
        }
        Err(e) => Err(e),
    }
}

#[allow(clippy::too_many_arguments)]
async fn list_budgets_inner(
    pool: &PgPool,
    eff_fy: Option<i32>,
    available_years: &[i32],
    budget_types: &[String],
    account_types: &[String],
    budget_type: Option<&str>,
    account_type: Option<&str>,
    ministry: Option<&str>,
    pgr_q: Option<&str>,
    limit: i64,
    offset: i64,
    use_query_syntax: bool,
) -> AppResult<BudgetListResponse> {
    let op = if use_query_syntax { "&@~" } else { "&@" };

    let apply_where = |qb: &mut QueryBuilder<'_, Postgres>| {
        qb.push(" WHERE 1=1");
        if let Some(fy) = eff_fy {
            qb.push(" AND fiscal_year = ").push_bind(fy);
        }
        if let Some(bt) = budget_type {
            qb.push(" AND budget_type = ").push_bind(bt.to_string());
        }
        if let Some(at) = account_type {
            qb.push(" AND account_type = ").push_bind(at.to_string());
        }
        if let Some(m) = ministry {
            qb.push(" AND ministry = ").push_bind(m.to_string());
        }
        if let Some(kw) = pgr_q {
            qb.push(" AND (ministry ")
                .push(op)
                .push(" ")
                .push_bind(kw.to_string())
                .push(" OR organization ")
                .push(op)
                .push(" ")
                .push_bind(kw.to_string())
                .push(" OR item_name ")
                .push(op)
                .push(" ")
                .push_bind(kw.to_string())
                .push(" OR subitem_name ")
                .push(op)
                .push(" ")
                .push_bind(kw.to_string())
                .push(" OR account_name ")
                .push(op)
                .push(" ")
                .push_bind(kw.to_string())
                .push(")");
        }
    };

    let mut sqb: QueryBuilder<'_, Postgres> = QueryBuilder::new(
        r#"
        SELECT
            COUNT(*)::bigint AS total,
            COALESCE(SUM(amount), 0)::bigint AS total_amount,
            COALESCE(SUM(prev_amount), 0)::bigint AS total_prev_amount
        FROM mof_budgets
        "#,
    );
    apply_where(&mut sqb);
    let sum_row = sqb
        .build()
        .fetch_one(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Budget summary failed: {e}")))?;
    let total: i64 = sum_row.try_get("total").unwrap_or(0);
    let total_amount: i64 = sum_row.try_get("total_amount").unwrap_or(0);
    let total_prev_amount: i64 = sum_row.try_get("total_prev_amount").unwrap_or(0);

    let mut mqb: QueryBuilder<'_, Postgres> = QueryBuilder::new(
        r#"
        SELECT
            ministry,
            COUNT(*)::bigint AS item_count,
            COALESCE(SUM(amount), 0)::bigint AS amount,
            COALESCE(SUM(prev_amount), 0)::bigint AS prev_amount,
            COALESCE(SUM(diff_amount), 0)::bigint AS diff_amount
        FROM mof_budgets
        "#,
    );
    apply_where(&mut mqb);
    mqb.push(" GROUP BY ministry ORDER BY amount DESC");
    let min_rows = mqb
        .build()
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Budget ministry aggregation failed: {e}")))?;

    let ministries = min_rows
        .into_iter()
        .map(|r| BudgetMinistrySummary {
            ministry: r.try_get("ministry").unwrap_or_default(),
            item_count: r.try_get("item_count").unwrap_or(0),
            amount: r.try_get("amount").unwrap_or(0),
            prev_amount: r.try_get("prev_amount").unwrap_or(0),
            diff_amount: r.try_get("diff_amount").unwrap_or(0),
        })
        .collect();

    let mut qb: QueryBuilder<'_, Postgres> = QueryBuilder::new(
        r#"
        SELECT
            id, fiscal_year, budget_type, account_type, account_name,
            ministry, organization, item_code, item_name, subitem_name,
            amount, prev_amount, diff_amount, note
        FROM mof_budgets
        "#,
    );
    apply_where(&mut qb);
    qb.push(" ORDER BY amount DESC, id ASC LIMIT ")
        .push_bind(limit)
        .push(" OFFSET ")
        .push_bind(offset);

    let rows = qb
        .build()
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Budget list query failed: {e}")))?;

    let items = rows
        .into_iter()
        .map(|r| BudgetItem {
            id: r.try_get("id").unwrap_or(0),
            fiscal_year: r.try_get("fiscal_year").unwrap_or(0),
            budget_type: r.try_get("budget_type").unwrap_or_default(),
            account_type: r.try_get("account_type").unwrap_or_default(),
            account_name: r.try_get("account_name").unwrap_or_default(),
            ministry: r.try_get("ministry").unwrap_or_default(),
            organization: r.try_get("organization").unwrap_or_default(),
            item_code: r.try_get("item_code").unwrap_or_default(),
            item_name: r.try_get("item_name").unwrap_or_default(),
            subitem_name: r.try_get("subitem_name").unwrap_or_default(),
            amount: r.try_get("amount").unwrap_or(0),
            prev_amount: r.try_get("prev_amount").unwrap_or(0),
            diff_amount: r.try_get("diff_amount").unwrap_or(0),
            note: r.try_get("note").unwrap_or_default(),
        })
        .collect();

    Ok(BudgetListResponse {
        fiscal_year: eff_fy,
        available_years: available_years.to_vec(),
        budget_types: budget_types.to_vec(),
        account_types: account_types.to_vec(),
        total,
        total_amount,
        total_prev_amount,
        ministries,
        items,
    })
}
