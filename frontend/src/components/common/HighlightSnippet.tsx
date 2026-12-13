import React from 'react';

/**
 * Safely renders PGroonga snippet HTML containing ONLY <mark>...</mark> tags.
 * Any other HTML is rendered as escaped plain text (zero XSS risk, no dangerouslySetInnerHTML).
 */
export function HighlightSnippet({
  html,
  className = '',
}: {
  html: string;
  className?: string;
}) {
  if (!html) return null;

  // Decode basic HTML entities that PGroonga's pgroonga_snippet_html may emit
  const decoded = html
    .replace(/&lt;mark&gt;/gi, '<mark>')
    .replace(/&lt;\/mark&gt;/gi, '</mark>');

  const parts = decoded.split(/(<mark>[\s\S]*?<\/mark>)/gi);

  return (
    <span className={`search-snippet ${className}`}>
      {parts.map((part, i) => {
        const m = part.match(/^<mark>([\s\S]*?)<\/mark>$/i);
        if (m) {
          return (
            <mark key={i} className="search-mark">
              {unescapeBasicEntities(m[1])}
            </mark>
          );
        }
        return <React.Fragment key={i}>{unescapeBasicEntities(part)}</React.Fragment>;
      })}
    </span>
  );
}

function unescapeBasicEntities(s: string): string {
  return s
    .replace(/&amp;/g, '&')
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&quot;/g, '"')
    .replace(/&#39;/g, "'");
}
