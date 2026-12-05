//! Snapshot and fork of whole clusters (ADR 0033).
//!
//! A [`Snapshot`] is a named, immutable capture of one cluster's API
//! state: its store (an O(1) clone, ADR 0002), CRD catalog, network and
//! PKI, plus what its shell needs to run it again: the names of the nodes
//! its kubelets serve and the directory its volumes lived in. Forking a
//! snapshot adds a cluster with the same objects, addresses (ADR 0032),
//! keys and nodes; only its provisioned volumes move to the fork's own
//! directory. Copying the volume directories, and everything else on the
//! host, is the shell's.

use kubemu_api::{Api, ApiResult, ClusterNetwork, ClusterState};

#[derive(Clone, Debug)]
pub struct Snapshot {
    /// The cluster it was taken from.
    source: String,
    state: ClusterState,
    nodes: Vec<String>,
    volume_root: String,
}

impl Snapshot {
    /// Captures `cluster`, whose kubelets serve `nodes` and whose
    /// volumes live under `volume_root`. Take it between controller
    /// rounds: writes suspended on admission webhooks are not part of it.
    pub fn save(
        api: &Api,
        cluster: &str,
        nodes: Vec<String>,
        volume_root: &str,
    ) -> ApiResult<Self> {
        Ok(Self {
            source: cluster.to_owned(),
            state: api.capture(cluster)?,
            nodes,
            volume_root: volume_root.to_owned(),
        })
    }

    /// Adds cluster `to` as a copy of this snapshot, its provisioned
    /// volumes moved under `volume_root`. Its kubelets must serve
    /// [`Snapshot::nodes`], and start afresh: they restart its pods as
    /// after a node reboot. Returns how many volumes moved.
    pub fn fork(&self, api: &mut Api, to: &str, volume_root: &str) -> ApiResult<usize> {
        api.restore(to, &self.state, &self.source)?;
        api.rehome_volumes(to, &self.volume_root, volume_root)
    }

    pub fn source(&self) -> &str {
        &self.source
    }

    /// The nodes its kubelets served, which a fork's kubelets serve too.
    pub fn nodes(&self) -> &[String] {
        &self.nodes
    }

    /// Where its volumes lived when it was taken.
    pub fn volume_root(&self) -> &str {
        &self.volume_root
    }

    pub fn network(&self) -> &ClusterNetwork {
        self.state.network()
    }

    /// What the API kept about the cluster.
    pub fn state(&self) -> &ClusterState {
        &self.state
    }
}

#[cfg(test)]
mod tests;
