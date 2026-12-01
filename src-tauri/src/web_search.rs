use reqwest::{redirect::Policy, Client, Url};
use serde::Serialize;
use std::time::Duration;

const SEARCH_URL: &str = "https://html.duckduckgo.com/html/";
const MAX_QUERY_BYTES: usize = 1024;
const MAX_RESPONSE_BYTES: usize = 1024 * 1024;
const MAX_RESULT_TEXT_CHARS: usize = 1200;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebSearchResult {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

pub async fn search_web(query: &str, limit: usize) -> Result<Vec<WebSearchResult>, String> {
    let query = query.trim();
    if query.is_empty() || query.len() > MAX_QUERY_BYTES {
        return Err("搜索词不能为空且不能超过 1 KiB。".to_owned());
    }
    let limit = limit.clamp(1, 8);
    let client = Client::builder()
        .https_only(true)
        .redirect(Policy::none())
        .timeout(Duration::from_secs(15))
        .user_agent("Cupbox Workstation web search/1.0")
        .build()
        .map_err(|_| "无法初始化网页搜索客户端。".to_owned())?;
    let mut search_url = Url::parse(SEARCH_URL).map_err(|_| "搜索服务地址无效。".to_owned())?;
    search_url.query_pairs_mut().append_pair("q", query);
    let response = client
        .get(search_url)
        .send()
        .await
        .map_err(|_| "网页搜索暂时无法连接。".to_owned())?;
    if !response.status().is_success() {
        return Err(format!(
            "网页搜索服务返回 HTTP {}。",
            response.status().as_u16()
        ));
    }
    if response
        .content_length()
        .is_some_and(|length| length > MAX_RESPONSE_BYTES as u64)
    {
        return Err("网页搜索响应超过 1 MiB 限制。".to_owned());
    }
    let mut response = response;
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "读取网页搜索结果失败。".to_owned())?
    {
        if body.len().saturating_add(chunk.len()) > MAX_RESPONSE_BYTES {
            return Err("网页搜索响应超过 1 MiB 限制。".to_owned());
        }
        body.extend_from_slice(&chunk);
    }
    let html = String::from_utf8_lossy(&body);
    Ok(parse_results(&html, limit))
}

fn parse_results(html: &str, limit: usize) -> Vec<WebSearchResult> {
    let mut results = Vec::new();
    let mut offset = 0;
    while results.len() < limit {
        let Some(relative) = html[offset..].find("class=\"result__a\"") else {
            break;
        };
        let marker = offset + relative;
        let Some(start) = html[..marker].rfind("<a ") else {
            offset = marker + 1;
            continue;
        };
        let Some(tag_end_rel) = html[marker..].find('>') else {
            break;
        };
        let tag_end = marker + tag_end_rel;
        let tag = &html[start..=tag_end];
        let Some(href) = attribute(tag, "href") else {
            offset = tag_end + 1;
            continue;
        };
        let Some(anchor_end_rel) = html[tag_end + 1..].find("</a>") else {
            break;
        };
        let anchor_end = tag_end + 1 + anchor_end_rel;
        let title = clean_html(&html[tag_end + 1..anchor_end]);
        let Some(url) = unwrap_result_url(&decode_entities(&href)) else {
            offset = anchor_end + 4;
            continue;
        };
        let tail = &html[anchor_end + 4..];
        let snippet = tail
            .find("class=\"result__snippet\"")
            .and_then(|idx| tail[..idx].rfind("<a ").map(|start| (idx, start)))
            .and_then(|(idx, _)| {
                let relative_end = tail[idx..].find('>')? + idx;
                let end = tail[relative_end + 1..].find('<')? + relative_end + 1;
                Some(clean_html(&tail[relative_end + 1..end]))
            })
            .unwrap_or_default();
        if !title.is_empty() {
            results.push(WebSearchResult {
                title: cap_chars(title, 240),
                url,
                snippet: cap_chars(snippet, MAX_RESULT_TEXT_CHARS),
            });
        }
        offset = anchor_end + 4;
    }
    results
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    let needle = format!("{name}=\"");
    let start = tag.find(&needle)? + needle.len();
    let end = tag[start..].find('"')? + start;
    Some(tag[start..end].to_owned())
}

fn unwrap_result_url(raw: &str) -> Option<String> {
    let url = match Url::parse(raw) {
        Ok(url) => url,
        Err(_) => Url::parse(SEARCH_URL).ok()?.join(raw).ok()?,
    };
    let target = if url
        .host_str()
        .is_some_and(|host| matches!(host, "duckduckgo.com" | "www.duckduckgo.com"))
    {
        url.query_pairs()
            .find(|(key, _)| key == "uddg")
            .map(|(_, value)| value.into_owned())?
    } else {
        url.to_string()
    };
    let target = Url::parse(&target).ok()?;
    matches!(target.scheme(), "http" | "https").then(|| target.to_string())
}

fn clean_html(value: &str) -> String {
    let mut text = String::with_capacity(value.len());
    let mut in_tag = false;
    for ch in value.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => text.push(ch),
            _ => {}
        }
    }
    decode_entities(&text)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn decode_entities(value: &str) -> String {
    value
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
}

fn cap_chars(value: String, max: usize) -> String {
    if value.chars().count() <= max {
        value
    } else {
        value.chars().take(max).collect()
    }
}
