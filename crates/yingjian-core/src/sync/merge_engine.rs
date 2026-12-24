use crate::models::*;
use std::collections::{BTreeMap, HashMap, HashSet};

fn merge_records(
    a: &[MovieRecord],
    b: &[MovieRecord],
    ta: &[Tombstone],
    tb: &[Tombstone],
) -> Snapshot {
    let mut rows = BTreeMap::<&str, &MovieRecord>::new();
    for row in a.iter().chain(b) {
        rows.entry(&row.id)
            .and_modify(|old| {
                if row.updated_at > old.updated_at
                    || (row.updated_at == old.updated_at
                        && row != *old
                        && serde_json::to_vec(row).unwrap() > serde_json::to_vec(old).unwrap())
                {
                    *old = row;
                }
            })
            .or_insert(row);
    }
    let mut deleted = BTreeMap::<&str, i64>::new();
    for t in ta.iter().chain(tb) {
        let time = deleted.entry(&t.id).or_default();
        *time = (*time).max(t.deleted_at);
    }
    let mut records = Vec::with_capacity(rows.len());
    for (id, row) in rows {
        if deleted.get(id).is_some_and(|&t| t >= row.updated_at) {
            continue;
        }
        deleted.remove(id);
        records.push(row.clone());
    }
    let tombstones = deleted
        .into_iter()
        .map(|(id, deleted_at)| Tombstone {
            id: id.into(),
            deleted_at,
        })
        .collect();
    Snapshot {
        records,
        tombstones,
    }
}

pub fn merge_snapshots(a: &Snapshot, b: &Snapshot) -> Snapshot {
    merge_records(&a.records, &b.records, &a.tombstones, &b.tombstones)
}

fn merge_entries<T: Clone>(
    a: &BTreeMap<String, T>,
    b: &BTreeMap<String, T>,
    rank: impl Fn(&T) -> (i64, bool),
) -> BTreeMap<String, T> {
    let mut merged = a.clone();
    for (k, v) in b {
        if merged.get(k).is_none_or(|old| rank(v) > rank(old)) {
            merged.insert(k.clone(), v.clone());
        }
    }
    merged
}

pub fn merge_poster_entries(a: &PosterEntries, b: &PosterEntries) -> PosterEntries {
    merge_entries(a, b, |v| (v.updated_at, v.r#match.is_some()))
}

pub fn merge_corrections(a: &CinemaCorrections, b: &CinemaCorrections) -> CinemaCorrections {
    merge_entries(a, b, |v| (v.updated_at, v.location.is_some()))
}

pub fn merge_synced_api_keys(
    a: Option<&SyncedApiKeys>,
    b: Option<&SyncedApiKeys>,
) -> Option<SyncedApiKeys> {
    fn pick(x: Option<&SyncedApiKey>, y: Option<&SyncedApiKey>) -> Option<SyncedApiKey> {
        let rank = |k: &SyncedApiKey| (k.updated_at, !k.value.is_empty());
        if y.map(rank) > x.map(rank) {
            y.cloned()
        } else {
            x.cloned()
        }
    }
    SyncedApiKeys {
        tmdb: pick(
            a.and_then(|k| k.tmdb.as_ref()),
            b.and_then(|k| k.tmdb.as_ref()),
        ),
        omdb: pick(
            a.and_then(|k| k.omdb.as_ref()),
            b.and_then(|k| k.omdb.as_ref()),
        ),
    }
    .into_option()
}

pub fn merge_sync_payloads(remote: &SyncPayload, local: &SyncPayload) -> SyncPayload {
    let Snapshot {
        records,
        tombstones,
    } = merge_records(
        &remote.records,
        &local.records,
        &remote.tombstones,
        &local.tombstones,
    );
    SyncPayload {
        records,
        tombstones,
        posters: merge_poster_entries(&remote.posters, &local.posters),
        cinema_corrections: merge_corrections(
            &remote.cinema_corrections,
            &local.cinema_corrections,
        ),
        api_keys: merge_synced_api_keys(remote.api_keys.as_ref(), local.api_keys.as_ref()),
    }
}

pub fn stamp_changes(
    mut previous: SyncPayload,
    mut next: Vec<MovieRecord>,
    now: i64,
) -> SyncPayload {
    let before: HashMap<_, _> = previous.records.iter().map(|r| (&r.id, r)).collect();
    for row in &mut next {
        if before.get(&row.id).copied() != Some(row) {
            row.updated_at = now;
        }
    }
    let live: HashSet<_> = next.iter().map(|r| &r.id).collect();
    previous.tombstones.retain(|t| !live.contains(&t.id));
    previous.tombstones.extend(
        previous
            .records
            .into_iter()
            .filter(|r| !live.contains(&r.id))
            .map(|r| Tombstone {
                id: r.id,
                deleted_at: now,
            }),
    );
    previous.records = next;
    previous
}
