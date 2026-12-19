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
    /// Sum of the verified cleanup estimates across all pages.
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
        let protected = self.guards()?;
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
            let rows = if req.mode == "cleanup" {
                self.cleanup_rows(paths)
            } else {
                make(&paths)
            };
            return Ok(Plan {
                total: rows.len() as u64,
                bytes: rows
                    .iter()
                    .filter(|r| matches!(r.risk.as_str(), "low" | "medium"))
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

        let mut plan = Plan {
            items: vec![],
            total: 0,
            bytes: 0,
        };
        for temp in ds_safety::operations::cleanup_roots() {
            if !temp.starts_with(root) {
                continue;
            }
            q.parent = Some(temp.to_string_lossy().into_owned());
            q.limit = 512;
            q.offset = 0;
            loop {
                let page = self.query(&q)?;
                let count = page.items.len() as u64;
                for row in
                    self.cleanup_rows(page.items.into_iter().map(|i| i.path.into()).collect())
                {
                    plan.bytes += row.bytes;
                    if plan.total >= req.offset && plan.items.len() < req.limit as usize {
                        plan.items.push(row);
                    }
                    plan.total += 1;
                }
                q.offset += count;
                if count == 0 || q.offset >= page.total {
                    break;
                }
            }
        }
        Ok(plan)
    }
    fn cleanup_rows(&self, paths: Vec<PathBuf>) -> Vec<PlanItem> {
        let Ok(protected) = self.guards() else {
            return vec![];
        };
        paths
            .into_iter()
            .filter(|p| ds_safety::operations::eligible(p, &protected, false))
            .map(|p| PlanItem {
                bytes: p.metadata().map(|m| m.len()).unwrap_or(0),
                path: p.to_string_lossy().into_owned(),
                target: None,
                risk: ds_safety::operations::cleanup_risk(&p).into(),
                reason: if ds_safety::operations::in_system_temp(&p) {
                    "system_temp"
                } else {
                    "temp_expired"
                }
                .into(),
                conflict: false,
                recoverable: true,
            })
            .collect()
    }
}
