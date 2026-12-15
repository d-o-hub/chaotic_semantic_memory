//! Namespace and table clearing, split out of `persistence_ops.rs` when the
//! counted clear pushed that file past the 500-LOC gate (#1151).
//!
//! Both operations run one transaction per call: the deletes, the namespace
//! revision bump and the commit are the same unit, so a failure rolls the whole
//! clear back rather than leaving a half-emptied namespace.

use libsql::params;

use crate::persistence::Persistence;
use csm_core_lib::error::{MemoryError, Result};

impl Persistence {
    pub async fn clear_namespace(&self, ns: &str) -> Result<()> {
        self.clear_namespace_counted(ns).await.map(|_| ())
    }

    /// Clear a namespace and report the number of `csm_concepts` rows the
    /// committed transaction removed (#1151).
    ///
    /// The count comes from the `DELETE` statement itself, not from a
    /// `SELECT COUNT(*)` before it: the statement's changed-row count is the
    /// same transaction's own report, so a namespace whose rows were already
    /// gone answers 0 and a concurrent writer cannot inflate it. Callers that
    /// only need the effect keep using [`Self::clear_namespace`].
    pub async fn clear_namespace_counted(&self, ns: &str) -> Result<usize> {
        let _permit = self.acquire_remote_slot().await?;
        let conn = self.connect().await?;
        conn.execute("BEGIN", ())
            .await
            .map_err(|e| MemoryError::database(format!("Failed to begin transaction: {e}")))?;

        // Dependents first, so the concept rows are the last thing standing
        // between the namespace and a clean delete; the concept `DELETE` is
        // executed on its own so its changed-row count can be returned.
        let dependents_first = [
            "DELETE FROM csm_associations WHERE namespace = ?1",
            "DELETE FROM csm_versions WHERE namespace = ?1",
        ];
        let dependents_last = [
            "DELETE FROM csm_hnsw_graph WHERE namespace = ?1",
            "DELETE FROM csm_canonical WHERE namespace = ?1",
            "DELETE FROM csm_absences WHERE namespace = ?1",
        ];

        for sql in &dependents_first {
            if let Err(e) = conn.execute(sql, params![ns]).await {
                let _ = conn.execute("ROLLBACK", ()).await;
                return Err(MemoryError::database(format!(
                    "Failed to clear namespace data: {e}"
                )));
            }
        }

        // `execute` reports the rows this statement changed; that is the count
        // the caller asked for, taken inside the transaction that commits it.
        let concepts_deleted = match conn
            .execute("DELETE FROM csm_concepts WHERE namespace = ?1", params![ns])
            .await
        {
            Ok(changed) => usize::try_from(changed).unwrap_or(usize::MAX),
            Err(e) => {
                let _ = conn.execute("ROLLBACK", ()).await;
                return Err(MemoryError::database(format!(
                    "Failed to clear namespace data: {e}"
                )));
            }
        };

        for sql in &dependents_last {
            if let Err(e) = conn.execute(sql, params![ns]).await {
                let _ = conn.execute("ROLLBACK", ()).await;
                return Err(MemoryError::database(format!(
                    "Failed to clear namespace data: {e}"
                )));
            }
        }

        if let Err(error) = self.bump_namespace_revision_with_conn(&conn, ns).await {
            let _ = conn.execute("ROLLBACK", ()).await;
            return Err(error);
        }

        conn.execute("COMMIT", ())
            .await
            .map_err(|e| MemoryError::database(format!("Failed to commit namespace clear: {e}")))?;
        Ok(concepts_deleted)
    }

    pub async fn clear_all(&self) -> Result<()> {
        let _permit = self.acquire_remote_slot().await?;
        let conn = self.connect().await?;
        conn.execute_batch(
            "BEGIN IMMEDIATE;
             DELETE FROM csm_associations;
             DELETE FROM csm_versions;
             DELETE FROM csm_concepts;
             DELETE FROM csm_hnsw_graph;
             DELETE FROM csm_canonical;
             DELETE FROM csm_absences;
             UPDATE csm_namespace_meta SET revision = revision + 1;
             COMMIT;",
        )
        .await
        .map_err(|e| MemoryError::database(format!("Failed to clear all data: {e}")))?;
        Ok(())
    }
}

#[cfg(all(test, feature = "persistence"))]
#[path = "persistence_clear_tests.rs"]
mod tests;
