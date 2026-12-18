# Cleanup rule register

| Field | Value |
| --- | --- |
| Identifier | `temp_expired` |
| Display name | Expired user temporary file · 过期用户临时文件 |
| Version targets | Windows 11 x64 and Windows 10 22H2 x64, pending native acceptance |
| Scope | Ordinary files immediately under the current user's known LocalAppData directory plus Temp. Environment overrides cannot broaden the scope. |
| Eligibility | Extension .tmp, last modification at least seven full days ago, ordinary unrecognized temporary content. A recognized signature for a personal file excludes the item. |
| Risk | Low candidate risk. Age and signature cannot establish that an application will never need a file again. |
| Exclusions | Protected paths, system and application locations outside the one permitted scope, links, multiple names for one physical file, offline files, hidden or system files, read-only files and failed metadata or open checks. |
| Estimate | Sum of eligible logical lengths. A selection subtotal applies to the visible page. No amount is reported as space already freed. |
| Recovery | No change occurs. There is nothing to restore. A later recycle operation must independently verify recovery support. |
| Execution | Disabled in the desktop application. A future execution must repeat every check against an authorized handle, record identity, outcome and recovery state, and honor cancellation. |

The scanner reads previews from the current index. The safety library reopens candidates. A failure to establish eligibility can only block or omit a candidate. Browser profiles, operating-system servicing, installer caches and unrelated personal files have no cleanup rules in this version. See [the implementation](../safety/src/lib.rs) and [the safety tests](../safety/src/tests.rs).
