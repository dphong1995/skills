//! `claude agents --json`: the sessions Claude Code itself lists (jobs and interactive sessions that are not viewers).

/// One session file as the fetch trigger sees it: path, sessionId, kind, parkedJobId, unwatched.
pub type AgentKey = (
    std::path::PathBuf,
    String,
    Option<String>,
    Option<String>,
    bool,
);

/// The session files a fetch was sent for, and when: a session counts as covered by the fetched list only if its file
/// (same path and sessionId) is in here.
#[derive(Clone, Debug)]
pub struct AgentsSent {
    pub at: std::time::SystemTime,
    pub keys: std::collections::BTreeSet<AgentKey>,
}

/// One entry of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentEntry {
    pub session_id: String,
    /// `interactive` or `background`. Kept, with `pid`, for the contract test.
    pub kind: String,
    pub pid: i32,
}

/// `None` when `json` is not a JSON array or any entry lacks a string `sessionId` (the format changed: not a usable list).
pub fn parse(json: &[u8]) -> Option<Vec<AgentEntry>> {
    let v: serde_json::Value = serde_json::from_slice(json).ok()?;
    let list = v.as_array()?;
    list.iter()
        .map(|e| {
            let session_id = e.get("sessionId")?.as_str()?.to_string();
            Some(AgentEntry {
                session_id,
                kind: e
                    .get("kind")
                    .and_then(|k| k.as_str())
                    .unwrap_or_default()
                    .to_string(),
                pid: e.get("pid").and_then(|p| p.as_i64()).unwrap_or(0) as i32,
            })
        })
        .collect()
}
