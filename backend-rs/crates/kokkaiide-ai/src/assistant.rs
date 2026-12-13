//! Zero-API-key Local Grounded Policy/Diet RAG Assistant + Optional Live LLM Providers + SSE Streaming.

use std::collections::HashSet;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use kokkaiide_db::{
    get_project_detail, get_question_detail, get_recipient_detail, get_speech_detail,
    list_diagnostics, unified_search, DiagnosticsQuery, PgPool, SearchParams,
};
use kokkaiide_models::{
    AiChatRequest, AiChatSyncResponse, AiCitation, AiMessage, AiProviderInfo,
    AiSessionCreateRequest, AiSettingsResponse, AiSettingsUpdateRequest, AiStatusResponse,
    AiThinkingStep, AppError, AppResult, DiagnosticItem, SearchBudgetHit, SearchProjectHit,
    SearchQuestionHit, SearchRecipientHit, SearchSpeechHit,
};
use kokkaiide_parser::format_yen_short;
use regex::Regex;
use serde_json::{json, Value};
use tokio::sync::mpsc;

use crate::http_client::build_http_client;
use crate::persistence::{
    self, default_base_url_for_provider, default_model_for_provider, StoredAiSettings,
};

const USER_AGENT: &str = "KokkaiIDE/0.1";
const OLLAMA_PROBE_MS: u64 = 400;
const LIVE_LLM_TIMEOUT_SECS: u64 = 120;

/// SSE events aligned 1:1 with `docs/API_CONTRACT.md` §11 (`meta`, `thinking`, `citations`, `delta`, `done`, `error`).
#[derive(Debug, Clone)]
pub enum AiStreamEvent {
    Meta {
        session_id: String,
        provider: String,
        model: String,
    },
    Thinking {
        step: String,
        detail: String,
    },
    Citations {
        citations: Vec<AiCitation>,
    },
    Delta {
        text: String,
    },
    Done {
        session_id: String,
        message_id: String,
        content: String,
        citations: Vec<AiCitation>,
        thinking_steps: Vec<AiThinkingStep>,
        provider_used: String,
        model_used: String,
        fallback_notice: Option<String>,
        latency_ms: i32,
    },
    Error {
        error: String,
    },
}

impl AiStreamEvent {
    pub fn event_name(&self) -> &'static str {
        match self {
            Self::Meta { .. } => "meta",
            Self::Thinking { .. } => "thinking",
            Self::Citations { .. } => "citations",
            Self::Delta { .. } => "delta",
            Self::Done { .. } => "done",
            Self::Error { .. } => "error",
        }
    }

    pub fn payload_json(&self) -> String {
        match self {
            Self::Meta {
                session_id,
                provider,
                model,
            } => json!({
                "session_id": session_id,
                "provider": provider,
                "model": model,
            })
            .to_string(),
            Self::Thinking { step, detail } => json!({
                "step": step,
                "detail": detail,
            })
            .to_string(),
            Self::Citations { citations } => json!({ "citations": citations }).to_string(),
            Self::Delta { text } => json!({ "text": text }).to_string(),
            Self::Done {
                session_id,
                message_id,
                content,
                citations,
                thinking_steps,
                provider_used,
                model_used,
                fallback_notice,
                latency_ms,
            } => json!({
                "session_id": session_id,
                "message_id": message_id,
                "content": content,
                "citations": citations,
                "thinking_steps": thinking_steps,
                "provider_used": provider_used,
                "model_used": model_used,
                "fallback_notice": fallback_notice,
                "latency_ms": latency_ms,
            })
            .to_string(),
            Self::Error { error } => json!({ "error": error }).to_string(),
        }
    }
}

pub struct AiService {
    pool: PgPool,
    http_client: reqwest::Client,
    ollama_probe_client: reqwest::Client,
}

impl AiService {
    pub fn new(pool: PgPool) -> Self {
        Self {
            pool,
            http_client: build_http_client(
                Duration::from_secs(LIVE_LLM_TIMEOUT_SECS),
                USER_AGENT,
                false,
            ),
            ollama_probe_client: build_http_client(
                Duration::from_millis(OLLAMA_PROBE_MS),
                USER_AGENT,
                true,
            ),
        }
    }

    async fn probe_ollama(&self, base_url: &str) -> bool {
        let base = if base_url.trim().is_empty() {
            "http://127.0.0.1:11434"
        } else {
            base_url.trim().trim_end_matches('/')
        };
        let url = format!("{base}/api/tags");
        self.ollama_probe_client
            .get(&url)
            .send()
            .await
            .map(|r| r.status().is_success())
            .unwrap_or(false)
    }

    pub async fn get_status(&self) -> AppResult<AiStatusResponse> {
        let settings = persistence::load_ai_settings(&self.pool).await?;
        let ollama_url = if settings.active_provider == "ollama" && !settings.base_url.is_empty() {
            settings.base_url.as_str()
        } else {
            default_base_url_for_provider("ollama")
        };
        let ollama_up = self.probe_ollama(ollama_url).await;

        let providers = vec![
            AiProviderInfo {
                id: "local".into(),
                label: "ローカル Grounded RAG (APIキー不要)".into(),
                configured: true,
                requires_key: false,
                default_model: default_model_for_provider("local").into(),
                base_url: String::new(),
            },
            AiProviderInfo {
                id: "ollama".into(),
                label: "Ollama (ローカルLLM)".into(),
                configured: ollama_up,
                requires_key: false,
                default_model: default_model_for_provider("ollama").into(),
                base_url: default_base_url_for_provider("ollama").into(),
            },
            AiProviderInfo {
                id: "openai".into(),
                label: "OpenAI 互換 API".into(),
                configured: settings.decrypted_api_key("openai").is_some(),
                requires_key: true,
                default_model: default_model_for_provider("openai").into(),
                base_url: default_base_url_for_provider("openai").into(),
            },
            AiProviderInfo {
                id: "gemini".into(),
                label: "Google Gemini API".into(),
                configured: settings.decrypted_api_key("gemini").is_some(),
                requires_key: true,
                default_model: default_model_for_provider("gemini").into(),
                base_url: default_base_url_for_provider("gemini").into(),
            },
            AiProviderInfo {
                id: "anthropic".into(),
                label: "Anthropic Claude API".into(),
                configured: settings.decrypted_api_key("anthropic").is_some(),
                requires_key: true,
                default_model: default_model_for_provider("anthropic").into(),
                base_url: default_base_url_for_provider("anthropic").into(),
            },
        ];

        Ok(AiStatusResponse {
            active_provider: settings.active_provider,
            active_model: settings.active_model,
            local_rag_available: true,
            providers,
        })
    }

    pub async fn get_settings(&self) -> AppResult<AiSettingsResponse> {
        let s = persistence::load_ai_settings(&self.pool).await?;
        Ok(s.to_sanitized_response())
    }

    pub async fn update_settings(
        &self,
        req: &AiSettingsUpdateRequest,
    ) -> AppResult<AiSettingsResponse> {
        let s = persistence::save_ai_settings(&self.pool, req).await?;
        Ok(s.to_sanitized_response())
    }

    /// Synchronous chat execution (`stream = false`).
    pub async fn chat_sync(&self, req: AiChatRequest) -> AppResult<AiChatSyncResponse> {
        let msg = self.execute_chat(req, None).await?;
        Ok(AiChatSyncResponse {
            session_id: msg.session_id.clone(),
            message: msg,
        })
    }

    /// Spawn streaming SSE chat task and return event receiver.
    pub fn chat_stream(
        self: &std::sync::Arc<Self>,
        req: AiChatRequest,
    ) -> mpsc::Receiver<AiStreamEvent> {
        let (tx, rx) = mpsc::channel::<AiStreamEvent>(64);
        let svc = std::sync::Arc::clone(self);
        tokio::spawn(async move {
            if let Err(err) = svc.execute_chat(req, Some(tx.clone())).await {
                let _ = tx
                    .send(AiStreamEvent::Error {
                        error: err.message().to_string(),
                    })
                    .await;
            }
        });
        rx
    }

    async fn execute_chat(
        &self,
        req: AiChatRequest,
        tx: Option<mpsc::Sender<AiStreamEvent>>,
    ) -> AppResult<AiMessage> {
        let started = Instant::now();
        let user_msg = req.message.trim();
        if user_msg.is_empty() {
            return Err(AppError::BadRequest("message must not be empty".into()));
        }

        let settings = persistence::load_ai_settings(&self.pool).await?;

        // Resolve or create persistent session
        let session_id = match req.session_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(sid) => {
                // Verify session exists
                let _ = persistence::get_session_with_messages(&self.pool, sid).await?;
                sid.to_string()
            }
            None => {
                let short_title: String = user_msg.chars().take(36).collect();
                let created = persistence::create_session(
                    &self.pool,
                    &AiSessionCreateRequest {
                        title: Some(short_title),
                        context_type: Some(req.context_type.clone()),
                        context_id: req.context_id.clone(),
                        fiscal_year: req.fiscal_year,
                        workspace_project_id: req.workspace_project_id.clone(),
                    },
                )
                .await?;
                created.id
            }
        };

        // Persist user message
        persistence::append_message(
            &self.pool,
            &session_id,
            "user",
            Some(req.action.as_str()),
            user_msg,
            None,
            &[],
            &[],
            None,
            None,
            None,
            0,
        )
        .await?;

        emit(
            &tx,
            AiStreamEvent::Meta {
                session_id: session_id.clone(),
                provider: settings.active_provider.clone(),
                model: settings.active_model.clone(),
            },
        )
        .await;

        let mut thinking_steps: Vec<AiThinkingStep> = Vec::new();
        let step1 = AiThinkingStep {
            step: "retrieve".into(),
            detail: "PGroonga で関連する行政事業・支出先・国会発言・健全性診断を検索しています..."
                .into(),
        };
        emit(
            &tx,
            AiStreamEvent::Thinking {
                step: step1.step.clone(),
                detail: step1.detail.clone(),
            },
        )
        .await;
        thinking_steps.push(step1);

        // Assemble grounded context from PostgreSQL + PGroonga
        let ctx = assemble_grounded_context(&self.pool, &req).await?;

        let step2 = AiThinkingStep {
            step: "analyze".into(),
            detail: format!(
                "参照コンテキスト取得完了: 行政事業 {} 件、支出先 {} 件、国会発言 {} 件、質問主意書 {} 件、健全性警告 {} 件",
                ctx.projects.len(),
                ctx.recipients.len(),
                ctx.speeches.len(),
                ctx.questions.len(),
                ctx.diagnostics.len(),
            ),
        };
        emit(
            &tx,
            AiStreamEvent::Thinking {
                step: step2.step.clone(),
                detail: step2.detail.clone(),
            },
        )
        .await;
        thinking_steps.push(step2);

        emit(
            &tx,
            AiStreamEvent::Citations {
                citations: ctx.citations.clone(),
            },
        )
        .await;

        let mut provider_used = settings.active_provider.clone();
        let mut model_used = settings.active_model.clone();
        let mut fallback_notice: Option<String> = None;

        let final_content = if settings.active_provider == "local" {
            let synth = synthesize_local_rag(user_msg, &ctx);
            stream_text_chunks(&tx, &synth).await;
            synth
        } else {
            let step3 = AiThinkingStep {
                step: "generate".into(),
                detail: format!(
                    "{} ({}) へ根拠コンテキスト付きプロンプトを送信しています...",
                    settings.active_provider, settings.active_model
                ),
            };
            emit(
                &tx,
                AiStreamEvent::Thinking {
                    step: step3.step.clone(),
                    detail: step3.detail.clone(),
                },
            )
            .await;
            thinking_steps.push(step3);

            match self.call_live_llm(&settings, user_msg, &ctx).await {
                Ok(text) if !text.trim().is_empty() => {
                    stream_text_chunks(&tx, &text).await;
                    text
                }
                Ok(_) => {
                    fallback_notice = Some(
                        "外部LLMが空の応答を返したため、ローカル Grounded RAG にフォールバックしました。"
                            .to_string(),
                    );
                    provider_used = "local".into();
                    model_used = "grounded-rag-v1".into();
                    let synth = synthesize_local_rag(user_msg, &ctx);
                    stream_text_chunks(&tx, &synth).await;
                    synth
                }
                Err(err) => {
                    fallback_notice = Some(format!(
                        "外部プロバイダ ({}) 呼び出しに失敗したため、ローカル Grounded RAG にフォールバックしました: {}",
                        settings.active_provider, err
                    ));
                    provider_used = "local".into();
                    model_used = "grounded-rag-v1".into();
                    let synth = synthesize_local_rag(user_msg, &ctx);
                    stream_text_chunks(&tx, &synth).await;
                    synth
                }
            }
        };

        let latency_ms = started.elapsed().as_millis() as i32;
        let saved_msg = persistence::append_message(
            &self.pool,
            &session_id,
            "assistant",
            Some(req.action.as_str()),
            &final_content,
            None,
            &thinking_steps,
            &ctx.citations,
            Some(&provider_used),
            Some(&model_used),
            fallback_notice.as_deref(),
            latency_ms,
        )
        .await?;

        emit(
            &tx,
            AiStreamEvent::Done {
                session_id: session_id.clone(),
                message_id: saved_msg.id.clone(),
                content: final_content,
                citations: ctx.citations,
                thinking_steps,
                provider_used,
                model_used,
                fallback_notice,
                latency_ms,
            },
        )
        .await;

        Ok(saved_msg)
    }

    async fn call_live_llm(
        &self,
        settings: &StoredAiSettings,
        user_msg: &str,
        ctx: &GroundedContext,
    ) -> Result<String, String> {
        let system_prompt = "あなたは日本の行政事業レビュー(RSシステム)・財務省予算書・国会会議録・質問主意書を横断分析する政策リサーチAIアシスタント(KokkaiIDE)です。提供された公式データ根拠のみに基づき、金額(億円/兆円)・執行率・再委託階層・発言者/委員会/日付を明示して簡潔かつ正確に日本語で回答してください。根拠にない数値や事実は推測しないでください。";
        let context_blob = build_llm_context_prompt(ctx);
        let user_prompt = format!("【参照データ】\n{context_blob}\n\n【質問】\n{user_msg}");

        match settings.active_provider.as_str() {
            "ollama" => {
                let base = if settings.base_url.trim().is_empty() {
                    default_base_url_for_provider("ollama")
                } else {
                    settings.base_url.trim().trim_end_matches('/')
                };
                let url = format!("{base}/api/chat");
                let body = json!({
                    "model": settings.active_model,
                    "stream": false,
                    "options": { "temperature": settings.temperature },
                    "messages": [
                        { "role": "system", "content": system_prompt },
                        { "role": "user", "content": user_prompt }
                    ]
                });
                let resp = self
                    .http_client
                    .post(&url)
                    .json(&body)
                    .send()
                    .await
                    .map_err(|e| format!("Ollama request failed: {e}"))?;
                if !resp.status().is_success() {
                    return Err(format!("Ollama HTTP {}", resp.status()));
                }
                let val: Value = resp.json().await.map_err(|e| e.to_string())?;
                val["message"]["content"]
                    .as_str()
                    .map(str::to_string)
                    .ok_or_else(|| "Missing message.content from Ollama".to_string())
            }
            "openai" => {
                let api_key = settings
                    .decrypted_api_key("openai")
                    .ok_or_else(|| "OpenAI API key is not configured".to_string())?;
                let base = if settings.base_url.trim().is_empty() {
                    default_base_url_for_provider("openai")
                } else {
                    settings.base_url.trim().trim_end_matches('/')
                };
                let url = format!("{base}/chat/completions");
                let body = json!({
                    "model": settings.active_model,
                    "temperature": settings.temperature,
                    "messages": [
                        { "role": "system", "content": system_prompt },
                        { "role": "user", "content": user_prompt }
                    ]
                });
                let resp = self
                    .http_client
                    .post(&url)
                    .bearer_auth(&api_key)
                    .json(&body)
                    .send()
                    .await
                    .map_err(|e| format!("OpenAI request failed: {e}"))?;
                if !resp.status().is_success() {
                    return Err(format!("OpenAI HTTP {}", resp.status()));
                }
                let val: Value = resp.json().await.map_err(|e| e.to_string())?;
                val["choices"][0]["message"]["content"]
                    .as_str()
                    .map(str::to_string)
                    .ok_or_else(|| "Missing choices[0].message.content from OpenAI".to_string())
            }
            "gemini" => {
                let api_key = settings
                    .decrypted_api_key("gemini")
                    .ok_or_else(|| "Gemini API key is not configured".to_string())?;
                let base = if settings.base_url.trim().is_empty() {
                    default_base_url_for_provider("gemini")
                } else {
                    settings.base_url.trim().trim_end_matches('/')
                };
                let url = format!(
                    "{base}/v1beta/models/{}:generateContent?key={}",
                    settings.active_model,
                    urlencoding::encode(&api_key)
                );
                let body = json!({
                    "system_instruction": { "parts": [{ "text": system_prompt }] },
                    "contents": [{ "role": "user", "parts": [{ "text": user_prompt }] }],
                    "generationConfig": { "temperature": settings.temperature }
                });
                let resp = self
                    .http_client
                    .post(&url)
                    .json(&body)
                    .send()
                    .await
                    .map_err(|e| format!("Gemini request failed: {e}"))?;
                if !resp.status().is_success() {
                    return Err(format!("Gemini HTTP {}", resp.status()));
                }
                let val: Value = resp.json().await.map_err(|e| e.to_string())?;
                val["candidates"][0]["content"]["parts"][0]["text"]
                    .as_str()
                    .map(str::to_string)
                    .ok_or_else(|| "Missing candidate text from Gemini".to_string())
            }
            "anthropic" => {
                let api_key = settings
                    .decrypted_api_key("anthropic")
                    .ok_or_else(|| "Anthropic API key is not configured".to_string())?;
                let base = if settings.base_url.trim().is_empty() {
                    default_base_url_for_provider("anthropic")
                } else {
                    settings.base_url.trim().trim_end_matches('/')
                };
                let url = format!("{base}/v1/messages");
                let body = json!({
                    "model": settings.active_model,
                    "max_tokens": 2048,
                    "system": system_prompt,
                    "messages": [{ "role": "user", "content": user_prompt }]
                });
                let resp = self
                    .http_client
                    .post(&url)
                    .header("x-api-key", &api_key)
                    .header("anthropic-version", "2023-06-01")
                    .json(&body)
                    .send()
                    .await
                    .map_err(|e| format!("Anthropic request failed: {e}"))?;
                if !resp.status().is_success() {
                    return Err(format!("Anthropic HTTP {}", resp.status()));
                }
                let val: Value = resp.json().await.map_err(|e| e.to_string())?;
                val["content"][0]["text"]
                    .as_str()
                    .map(str::to_string)
                    .ok_or_else(|| "Missing content[0].text from Anthropic".to_string())
            }
            other => Err(format!("Unknown provider: {other}")),
        }
    }
}

async fn emit(tx: &Option<mpsc::Sender<AiStreamEvent>>, ev: AiStreamEvent) {
    if let Some(ch) = tx {
        let _ = ch.send(ev).await;
    }
}

async fn stream_text_chunks(tx: &Option<mpsc::Sender<AiStreamEvent>>, full_text: &str) {
    if tx.is_none() {
        return;
    }
    let chars: Vec<char> = full_text.chars().collect();
    for chunk in chars.chunks(40) {
        let piece: String = chunk.iter().collect();
        emit(tx, AiStreamEvent::Delta { text: piece }).await;
    }
}

pub(crate) fn extract_search_keywords(text: &str) -> Vec<String> {
    static KW_RE: OnceLock<Regex> = OnceLock::new();
    let re = KW_RE.get_or_init(|| {
        Regex::new(r"[一-龥々ヶヵ]{2,}|[ァ-ヶー]{2,}|[A-Za-z0-9]{2,}").unwrap()
    });
    const STOP: &[&str] = &[
        "について", "ください", "してください", "教えて", "要約", "確認", "分析", "整理",
        "比較", "一覧", "教えてくだ", "事業", "予算", "国会", "発言", "問題", "課題",
        "リスク", "状況", "詳細", "内容", "金額", "年度", "政府", "大臣", "委員会",
        "すべて", "適切", "執行", "契約", "確認して", "調べて",
    ];
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for m in re.find_iter(text) {
        let tok = m.as_str();
        if tok.chars().count() < 2 || STOP.contains(&tok) {
            continue;
        }
        if seen.insert(tok.to_string()) {
            out.push(tok.to_string());
        }
        if out.len() >= 6 {
            break;
        }
    }
    out
}

#[derive(Default)]
struct GroundedContext {
    focused_summary: Option<String>,
    projects: Vec<SearchProjectHit>,
    speeches: Vec<SearchSpeechHit>,
    recipients: Vec<SearchRecipientHit>,
    questions: Vec<SearchQuestionHit>,
    budgets: Vec<SearchBudgetHit>,
    diagnostics: Vec<DiagnosticItem>,
    citations: Vec<AiCitation>,
}

async fn assemble_grounded_context(
    pool: &PgPool,
    req: &AiChatRequest,
) -> AppResult<GroundedContext> {
    let mut ctx = GroundedContext::default();
    let mut search_terms = extract_search_keywords(&req.message);
    let mut ministry_hint: Option<String> = None;

    // Detect explicit ministry mention in user question
    for m in [
        "デジタル庁",
        "内閣官房",
        "内閣府",
        "総務省",
        "法務省",
        "外務省",
        "財務省",
        "文部科学省",
        "厚生労働省",
        "農林水産省",
        "経済産業省",
        "国土交通省",
        "環境省",
        "防衛省",
        "こども家庭庁",
        "復興庁",
    ] {
        if req.message.contains(m) {
            ministry_hint = Some(m.to_string());
            break;
        }
    }

    // 1. Load focused active IDE context if provided
    if let Some(cid) = req.context_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        match req.context_type.as_str() {
            "project" => {
                if let Ok(detail) = get_project_detail(pool, cid, req.fiscal_year).await {
                    let p = &detail.project;
                    let rate = p
                        .execution_rate
                        .map(|r| format!("{r:.1}%"))
                        .unwrap_or_else(|| "N/A".into());
                    let sb = detail
                        .expenditure_summary
                        .single_bid_ratio
                        .map(|r| format!("{:.1}%", r * 100.0))
                        .unwrap_or_else(|| "0.0%".into());
                    ctx.focused_summary = Some(format!(
                        "【現在開いている行政事業】{}（{} / ID:{} / FY{}）\n- 歳出予算現額: {}（当初 {} / 補正 {} / 繰越 {}）\n- 執行額: {}（執行率 {}） / 翌年度要求額: {}\n- 支出先: {}社 / ブロック数 {} / 最大再委託深度 {} 階層 / 随契・一者応札比率 {}\n- 事業概要: {}",
                        p.project_name,
                        p.ministry,
                        p.project_id,
                        p.fiscal_year,
                        format_yen_short(p.total_budget),
                        format_yen_short(p.initial_budget),
                        format_yen_short(p.supplementary_budget),
                        format_yen_short(p.carryover),
                        format_yen_short(p.execution_amount),
                        rate,
                        format_yen_short(p.next_year_request),
                        detail.expenditure_summary.recipient_count,
                        detail.expenditure_summary.block_count,
                        detail.expenditure_summary.max_subcontract_depth,
                        sb,
                        p.summary.chars().take(260).collect::<String>(),
                    ));
                    ctx.citations.push(AiCitation {
                        kind: "project".into(),
                        id: p.project_id.clone(),
                        fiscal_year: Some(p.fiscal_year),
                        title: format!("{} ({})", p.project_name, p.ministry),
                        subtitle: format!(
                            "FY{} 予算 {} / 執行率 {}",
                            p.fiscal_year,
                            format_yen_short(p.total_budget),
                            rate
                        ),
                        snippet: p.summary.chars().take(120).collect(),
                    });
                    for d in detail.diagnostics.iter().take(5) {
                        ctx.diagnostics.push(d.clone());
                    }
                    search_terms.insert(0, p.project_name.clone());
                }
            }
            "speech" => {
                if let Ok(detail) = get_speech_detail(pool, cid).await {
                    let s = &detail.speech;
                    ctx.focused_summary = Some(format!(
                        "【現在開いている国会発言】{}（{} / {} {} {}）\n- 発言抜粋: {}",
                        s.speaker,
                        s.speaker_position,
                        s.house,
                        s.meeting_name,
                        s.meeting_date,
                        s.speech_text.chars().take(360).collect::<String>()
                    ));
                    ctx.citations.push(AiCitation {
                        kind: "speech".into(),
                        id: s.speech_id.clone(),
                        fiscal_year: None,
                        title: format!("{} ({} {})", s.speaker, s.house, s.meeting_name),
                        subtitle: format!("{} / 第{}回国会", s.meeting_date, s.session_number),
                        snippet: s.speech_text.chars().take(120).collect(),
                    });
                }
            }
            "recipient" => {
                if let Ok(detail) = get_recipient_detail(pool, cid, req.fiscal_year).await {
                    let sb = detail
                        .summary
                        .single_bid_ratio
                        .map(|r| format!("{:.1}%", r * 100.0))
                        .unwrap_or_else(|| "0.0%".into());
                    ctx.focused_summary = Some(format!(
                        "【現在開いている支出先法人】{}（法人番号: {}）\n- 累計受領額: {}（{}事業 / {}府省庁 / 随契・一者応札比率 {}）",
                        detail.recipient_name,
                        detail.corporate_number,
                        format_yen_short(detail.summary.total_amount),
                        detail.summary.project_count,
                        detail.summary.ministry_count,
                        sb,
                    ));
                    ctx.citations.push(AiCitation {
                        kind: "recipient".into(),
                        id: detail.corporate_number.clone(),
                        fiscal_year: req.fiscal_year,
                        title: detail.recipient_name.clone(),
                        subtitle: format!(
                            "法人番号 {} / 計 {}",
                            detail.corporate_number,
                            format_yen_short(detail.summary.total_amount)
                        ),
                        snippet: format!(
                            "{}府省庁・{}事業に支出",
                            detail.summary.ministry_count, detail.summary.project_count
                        ),
                    });
                    search_terms.insert(0, detail.recipient_name.clone());
                }
            }
            "question" => {
                if let Ok(detail) = get_question_detail(pool, cid).await {
                    let q = &detail.question;
                    ctx.focused_summary = Some(format!(
                        "【現在開いている質問主意書】{}（提出: {} / 提出日 {} / 答弁日 {}）",
                        q.title, q.submitter, q.submitted_date, q.answered_date
                    ));
                    ctx.citations.push(AiCitation {
                        kind: "question".into(),
                        id: q.question_id.clone(),
                        fiscal_year: None,
                        title: q.title.clone(),
                        subtitle: format!("第{}回国会 {} ({})", q.session_number, q.house, q.submitter),
                        snippet: q.question_text.chars().take(120).collect(),
                    });
                }
            }
            _ => {}
        }
    }

    // 2. Run PGroonga unified search using extracted keywords (OR query for rich recall)
    let search_q = if !search_terms.is_empty() {
        search_terms
            .iter()
            .take(3)
            .cloned()
            .collect::<Vec<_>>()
            .join(" OR ")
    } else if let Some(ref m) = ministry_hint {
        m.clone()
    } else {
        req.message.chars().take(30).collect()
    };

    if let Ok(sr) = unified_search(
        pool,
        &SearchParams {
            q: search_q.clone(),
            scope: "all".into(),
            fiscal_year: req.fiscal_year,
            ministry: ministry_hint.clone(),
            house: None,
            limit: Some(5),
            offset: 0,
        },
    )
    .await
    {
        ctx.projects = sr.results.projects;
        ctx.speeches = sr.results.speeches;
        ctx.recipients = sr.results.recipients;
        ctx.questions = sr.results.questions;
        ctx.budgets = sr.results.budgets;
    }

    // 3. Retrieve relevant Fiscal Linter diagnostics
    let rule_hint = if req.message.contains("再委託") || req.message.contains("中抜き") {
        Some("DEEP_SUBCONTRACT".to_string())
    } else if req.message.contains("随意契約") || req.message.contains("一者応札") {
        Some("SINGLE_BID_HIGH".to_string())
    } else if req.message.contains("執行率") || req.message.contains("繰越") || req.message.contains("不用") {
        Some("LOW_EXECUTION".to_string())
    } else if req.message.contains("KPI") || req.message.contains("目標") {
        Some("KPI_DRIFT".to_string())
    } else if req.message.contains("重複") {
        Some("POLICY_OVERLAP".to_string())
    } else {
        None
    };

    if let Ok(dr) = list_diagnostics(
        pool,
        &DiagnosticsQuery {
            rule_code: rule_hint,
            severity: None,
            ministry: ministry_hint,
            fiscal_year: req.fiscal_year,
            target_type: None,
            target_id: None,
            q: if ctx.diagnostics.is_empty() && !search_terms.is_empty() {
                Some(search_terms[0].clone())
            } else {
                None
            },
            limit: 6,
            offset: 0,
        },
    )
    .await
    {
        for item in dr.items {
            if !ctx.diagnostics.iter().any(|d| d.id == item.id) {
                ctx.diagnostics.push(item);
            }
        }
    }

    // Build deduplicated clickable citations
    let mut seen_cits: HashSet<(String, String)> = ctx
        .citations
        .iter()
        .map(|c| (c.kind.clone(), c.id.clone()))
        .collect();

    for p in ctx.projects.iter().take(4) {
        if seen_cits.insert(("project".into(), p.project_id.clone())) {
            let rate = p
                .execution_rate
                .map(|r| format!(" / 執行率 {r:.1}%"))
                .unwrap_or_default();
            ctx.citations.push(AiCitation {
                kind: "project".into(),
                id: p.project_id.clone(),
                fiscal_year: Some(p.fiscal_year),
                title: format!("{} ({})", p.project_name, p.ministry),
                subtitle: format!("FY{} 予算 {}{}", p.fiscal_year, format_yen_short(p.total_budget), rate),
                snippet: strip_html_marks(&p.snippet_html),
            });
        }
    }
    for s in ctx.speeches.iter().take(3) {
        if seen_cits.insert(("speech".into(), s.speech_id.clone())) {
            ctx.citations.push(AiCitation {
                kind: "speech".into(),
                id: s.speech_id.clone(),
                fiscal_year: None,
                title: format!("{} ({} {})", s.speaker, s.house, s.meeting_name),
                subtitle: format!("{} / 第{}回国会", s.meeting_date, s.session_number),
                snippet: strip_html_marks(&s.snippet_html),
            });
        }
    }
    for r in ctx.recipients.iter().take(2) {
        if seen_cits.insert(("recipient".into(), r.corporate_number.clone())) {
            ctx.citations.push(AiCitation {
                kind: "recipient".into(),
                id: r.corporate_number.clone(),
                fiscal_year: req.fiscal_year,
                title: r.recipient_name.clone(),
                subtitle: format!(
                    "法人番号 {} / 計 {} ({}事業)",
                    r.corporate_number,
                    format_yen_short(r.total_amount),
                    r.project_count
                ),
                snippet: strip_html_marks(&r.snippet_html),
            });
        }
    }
    for d in ctx.diagnostics.iter().take(3) {
        if seen_cits.insert(("diagnostic".into(), d.id.clone())) {
            ctx.citations.push(AiCitation {
                kind: "diagnostic".into(),
                id: d.target_id.clone(),
                fiscal_year: Some(d.fiscal_year),
                title: format!("[{}] {}", d.rule_label, d.project_name),
                subtitle: format!("{} / FY{} / {}", d.ministry, d.fiscal_year, d.severity),
                snippet: d.title.clone(),
            });
        }
    }

    Ok(ctx)
}

fn strip_html_marks(s: &str) -> String {
    s.replace("<mark>", "")
        .replace("</mark>", "")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

fn build_llm_context_prompt(ctx: &GroundedContext) -> String {
    let mut parts = Vec::new();
    if let Some(ref f) = ctx.focused_summary {
        parts.push(f.clone());
    }
    if !ctx.projects.is_empty() {
        let mut s = String::from("## 関連する行政事業レビュー事業\n");
        for p in ctx.projects.iter().take(5) {
            let rate = p
                .execution_rate
                .map(|r| format!("{r:.1}%"))
                .unwrap_or_else(|| "N/A".into());
            s.push_str(&format!(
                "- [FY{} ID:{}] {}（{}）: 予算 {} / 執行 {} (執行率 {})\n",
                p.fiscal_year,
                p.project_id,
                p.project_name,
                p.ministry,
                format_yen_short(p.total_budget),
                format_yen_short(p.execution_amount),
                rate
            ));
        }
        parts.push(s);
    }
    if !ctx.diagnostics.is_empty() {
        let mut s = String::from("## 財政・行政健全性 Linter 検出事項\n");
        for d in ctx.diagnostics.iter().take(5) {
            s.push_str(&format!(
                "- [{} / {}] {}（{} FY{}）: {}\n",
                d.rule_code, d.severity, d.project_name, d.ministry, d.fiscal_year, d.title
            ));
        }
        parts.push(s);
    }
    if !ctx.speeches.is_empty() {
        let mut s = String::from("## 関連する国会会議録発言\n");
        for sp in ctx.speeches.iter().take(4) {
            s.push_str(&format!(
                "- {}（{} / {} {} {}）: {}\n",
                sp.speaker,
                sp.speaker_position,
                sp.house,
                sp.meeting_name,
                sp.meeting_date,
                strip_html_marks(&sp.snippet_html)
            ));
        }
        parts.push(s);
    }
    if !ctx.recipients.is_empty() {
        let mut s = String::from("## 関連する主要支出先法人\n");
        for r in ctx.recipients.iter().take(3) {
            let sb = r
                .single_bid_ratio
                .map(|v| format!("{:.1}%", v * 100.0))
                .unwrap_or_else(|| "N/A".into());
            s.push_str(&format!(
                "- {}（法人番号 {}）: 計 {} / {}事業・{}府省庁 / 随契・一者応札比率 {}\n",
                r.recipient_name,
                r.corporate_number,
                format_yen_short(r.total_amount),
                r.project_count,
                r.ministry_count,
                sb
            ));
        }
        parts.push(s);
    }
    parts.join("\n")
}

fn synthesize_local_rag(user_msg: &str, ctx: &GroundedContext) -> String {
    let mut out = String::new();
    out.push_str(&format!("### 政策・予算・国会審議 根拠サマリー\n\n"));
    out.push_str(&format!(
        "> 照会内容: **{}**\n\n",
        user_msg.replace('\n', " ")
    ));

    if let Some(ref focused) = ctx.focused_summary {
        out.push_str(focused);
        out.push_str("\n\n");
    }

    if !ctx.projects.is_empty() {
        out.push_str("#### 1. 関連する行政事業レビュー事業（RSシステム）\n");
        for p in ctx.projects.iter().take(5) {
            let rate = p
                .execution_rate
                .map(|r| format!("{r:.1}%"))
                .unwrap_or_else(|| "未確定".into());
            out.push_str(&format!(
                "- **{}**（{} / FY{} / ID:`{}`）\n  - 歳出予算現額: **{}** ／ 執行額: **{}**（執行率 **{}**）\n",
                p.project_name,
                p.ministry,
                p.fiscal_year,
                p.project_id,
                format_yen_short(p.total_budget),
                format_yen_short(p.execution_amount),
                rate
            ));
        }
        out.push('\n');
    }

    if !ctx.diagnostics.is_empty() {
        out.push_str("#### 2. 財政・行政健全性 Linter による主要リスク指摘\n");
        for d in ctx.diagnostics.iter().take(5) {
            let badge = match d.severity.as_str() {
                "error" => "ERROR",
                "warning" => "WARN",
                _ => "INFO",
            };
            out.push_str(&format!(
                "- `[{} / {}]` **{}**（{}・FY{}）: {}\n",
                badge, d.rule_code, d.project_name, d.ministry, d.fiscal_year, d.title
            ));
        }
        out.push('\n');
    }

    if !ctx.recipients.is_empty() {
        out.push_str("#### 3. 主な支出先法人・契約状況\n");
        for r in ctx.recipients.iter().take(3) {
            let sb = r
                .single_bid_ratio
                .map(|v| format!("{:.1}%", v * 100.0))
                .unwrap_or_else(|| "N/A".into());
            out.push_str(&format!(
                "- **{}**（法人番号 `{}`）: 累計 **{}**（{}事業・{}府省庁／随契・一者応札比率 **{}**）\n",
                r.recipient_name,
                r.corporate_number,
                format_yen_short(r.total_amount),
                r.project_count,
                r.ministry_count,
                sb
            ));
        }
        out.push('\n');
    }

    if !ctx.speeches.is_empty() {
        out.push_str("#### 4. 国会会議録における関連審議・答弁\n");
        for s in ctx.speeches.iter().take(4) {
            out.push_str(&format!(
                "- **{}**（{}／{}・{}・{}）: 「{}」\n",
                s.speaker,
                if s.speaker_position.is_empty() {
                    s.speaker_group.as_str()
                } else {
                    s.speaker_position.as_str()
                },
                s.house,
                s.meeting_name,
                s.meeting_date,
                strip_html_marks(&s.snippet_html)
            ));
        }
        out.push('\n');
    }

    if !ctx.questions.is_empty() {
        out.push_str("#### 5. 関連する質問主意書・答弁書\n");
        for q in ctx.questions.iter().take(2) {
            out.push_str(&format!(
                "- **{}**（第{}回国会 {} / 提出: {} / 提出日 {}）\n",
                q.title, q.session_number, q.house, q.submitter, q.submitted_date
            ));
        }
        out.push('\n');
    }

    if ctx.projects.is_empty()
        && ctx.speeches.is_empty()
        && ctx.recipients.is_empty()
        && ctx.diagnostics.is_empty()
        && ctx.focused_summary.is_none()
    {
        out.push_str("該当する行政事業・国会発言・支出先データがデータベース内で見つかりませんでした。府省庁名・事業名・法人名・具体的な政策キーワードを含めて再度お問い合わせください。\n");
    } else {
        out.push_str("---\n*※上記は KokkaiIDE ローカル Grounded RAG が PostgreSQL + PGroonga の公式登録データから直接集計・引用した回答です。右下の参照カードから各原本へワンクリックで遷移できます。*");
    }

    out
}
