use crate::{engine, Query, Result, Service};
use ds_safety::{preview, PlanItem};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(serde::Deserialize)]
pub struct PlanRequest {
    pub root: String,
    pub mode: String,
    pub target: Option<String>,
    pub group: String,
    pub offset: u64,
    pub limit: u64,
    pub paths: Vec<String>,
}

#[derive(Serialize, Debug)]
pub struct Plan {
    pub items: Vec<PlanItem>,
    pub total: u64,
    /// Sum of the verified low-risk cleanup estimates across all pages.
    pub bytes: u64,
}

impl Service {
    pub fn plan(&self, req: PlanRequest) -> Result<Plan> {
        self.authorized(&req.root)?;
        if req.paths.len() > 2_000
            || !(1..=500).contains(&req.limit)
            || req.offset > i64::MAX as u64
            || !matches!(req.mode.as_str(), "organize" | "migrate" | "cleanup")
            || !matches!(
                req.group.as_str(),
                "year" | "month" | "type" | "extension" | "size"
            )
        {
            return Err("Invalid preview options".into());
        }
        if let Some(t) = &req.target {
            self.authorized(t)?;
        }
        let mut protected: Vec<PathBuf> = self
            .store
            .preferences()?
            .protected
            .into_iter()
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .collect();
        protected.push(self.folder.clone());
        let root = Path::new(&req.root);
        let make = |paths: &[PathBuf]| {
            preview(
                root,
                paths,
                &protected,
                &req.mode,
                req.target.as_deref().map(Path::new),
                &req.group,
            )
        };
        if !req.paths.is_empty() {
            // Resolve every selection against the actual current index. The
            // safety crate independently reopens sources and checks policy.
            let mut paths = Vec::with_capacity(req.paths.len());
            for raw in &req.paths {
                let p = Path::new(raw);
                if !p.starts_with(root) || engine::lookup(&self.index, root, p)?.is_none() {
                    return Err("Selection no longer exists in this scan".into());
                }
                paths.push(p.to_path_buf());
            }
            let rows = make(&paths);
            return Ok(Plan {
                total: rows.len() as u64,
                bytes: rows
                    .iter()
                    .filter(|r| r.risk == "low")
                    .fold(0_u64, |sum, r| sum.saturating_add(r.bytes)),
                items: rows
                    .into_iter()
                    .skip(req.offset as usize)
                    .take(req.limit as usize)
                    .collect(),
            });
        }

        let mut q = Query {
            root: req.root.clone(),
            kind: "file".into(),
            sort: "bytes".into(),
            desc: true,
            limit: req.limit,
            offset: req.offset,
            ..Query::default()
        };
        if req.mode != "cleanup" {
            let page = self.query(&q)?;
            let paths: Vec<_> = page
                .items
                .into_iter()
                .map(|e| PathBuf::from(e.path))
                .collect();
            return Ok(Plan {
                items: make(&paths),
                total: page.total,
                bytes: 0,
            });
        }

        // The v1 allowlist is intentionally limited to the current user's
        // local Temp directory. Never enumerate the contents of the whole disk
        // merely to compute a page of cleanup candidates.
        let mut plan = Plan {
            items: vec![],
            total: 0,
            bytes: 0,
        };
        let Some(temp) = self.temp.as_deref() else {
            return Ok(plan);
        };
        if !temp.starts_with(root) {
            return Ok(plan);
        }
        q.parent = Some(temp.to_str().ok_or("Unsupported folder")?.to_owned());
        q.search = ".tmp".into();
        q.limit = 512;
        q.offset = 0;
        loop {
            let page = self.query(&q)?;
            let count = page.items.len() as u64;
            let paths: Vec<_> = page
                .items
                .into_iter()
                .map(|e| PathBuf::from(e.path))
                .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("tmp")))
                .collect();
            for entry in make(&paths).into_iter().filter(|r| r.risk == "low") {
                plan.bytes = plan.bytes.saturating_add(entry.bytes);
                if plan.total >= req.offset && (plan.items.len() as u64) < req.limit {
                    plan.items.push(entry);
                }
                plan.total += 1;
            }
            q.offset += count;
            if q.offset >= page.total || count == 0 {
                break;
            }
        }
        Ok(plan)
    }
}
