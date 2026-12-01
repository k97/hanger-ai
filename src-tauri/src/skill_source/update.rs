//! The person's Update (plan `docs/plans/2026-12-01-agent-skill-search-and-install.md`, S2b.2, 4.4 "Update"). The Update button in the
//! inspector calls this; nothing the Agent runs does, and `HOST_TOOLS` has no row that could (`skill_update_propose_tests`).
//!
//! It starts from Hanger's own install record and from nothing a skill's files say: the repository, its id, the folder and the
//! installed commit are the record's. It asks GitHub for the repository's current commit; the same commit, or a newer one whose folder
//! has the tree sha on the record, is "up to date" and files nothing. Otherwise it pins, fetches and stages exactly as the Agent's
//! install does (`pin`, `fetch::stage`) and files `Ask::InstallSkill` with `update_of` set, which the person approves on the same
//! band. Every refusal is a code, and every refusal that can be known from the disk is given before any request is made.

use std::time::Duration;

use serde::Serialize;

use super::fetch::{self, Fetcher};
use super::pin::{pin_update, Known};
use super::records;
use crate::mcp_server::places::ServerPlaces;
use crate::mcp_server::proposals::{self, Ask, MAX_WAITING};

const PIN_DEADLINE: Duration = Duration::from_secs(30);
const FETCH_DEADLINE: Duration = Duration::from_secs(60);

/// What the button learns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Outcome {
    /// The installed commit, or its folder's tree, is what the repository has now: nothing was filed.
    UpToDate,
    /// A proposal is waiting in the band.
    Filed { proposal_id: String },
}

/// `propose` against GitHub itself: the one place the person's command builds that fetcher.
pub async fn propose_on_github(places: &ServerPlaces, name: &str, now_ms: i64) -> Result<Outcome, String> {
    propose(places, &Fetcher::github(), name, now_ms).await
}

/// Files an Update of `name`, or says why it cannot. `Err` is a code and nothing else (no GitHub or disk text crosses).
pub async fn propose(places: &ServerPlaces, fetcher: &Fetcher, name: &str, now_ms: i64) -> Result<Outcome, String> {
    let record = records::update_target(&records::records_dir(&places.data_dir), &places.skills.store, name).map_err(|r| r.code().to_string())?;
    let waiting = proposals::waiting(&places.proposals, now_ms);
    if waiting.len() >= MAX_WAITING {
        return Err("queue_full".into());
    }
    if waiting.iter().any(|w| matches!(&w.ask, Ask::InstallSkill { update_of: Some(of), .. } if *of == record.id)) {
        return Err("already_waiting".into());
    }
    let known = Known { repo_id: record.repo_id, commit: &record.commit, tree_sha: &record.tree_sha };
    let skill_path = format!("{}/SKILL.md", record.folder);
    let Some(pinned) = pin_update(fetcher, &record.repo, &skill_path, &known, || Ok(()), PIN_DEADLINE).await.map_err(|e| e.code().to_string())? else {
        return Ok(Outcome::UpToDate);
    };
    let nonce = uuid::Uuid::new_v4().to_string();
    let staged = fetch::stage(fetcher, &pinned, &places.data_dir, &nonce, FETCH_DEADLINE).await.map_err(|e| e.code().to_string())?;
    let ask = Ask::InstallSkill {
        repo: pinned.repo,
        repo_id: pinned.repo_id,
        commit: pinned.commit,
        folder: pinned.folder,
        tree_sha: pinned.tree_sha,
        staging: staged.name.clone(),
        name: pinned.name,
        files: pinned.files,
        found_by: record.found_by.clone(),
        update_of: Some(record.id),
    };
    match proposals::propose_update(places, ask, now_ms) {
        Ok(filed) => Ok(Outcome::Filed { proposal_id: filed.result.id }),
        Err(refusal) => {
            // Nothing will ever read these bytes.
            fetch::discard(&places.data_dir, &staged.name);
            Err(refusal.code().to_string())
        }
    }
}
