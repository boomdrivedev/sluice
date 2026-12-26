//! What the remote of a branch's repository said to this host's pushes. No
//! event says any of it.

/// What a remote said to a push.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemoteSaid {
    /// It was not reached, or it refused the credential.
    Unreached,
    /// It refused to move the branch's lead ref, though the ref's value was
    /// the one expected.
    LeadRefused,
    /// It answered, also a push that changes nothing.
    Answered,
    /// It moved the branch's lead ref.
    LeadMoved,
}

/// What this host waits for before it asks a remote again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RemoteWaits {
    /// The remote was not reached or refused the credential, and the wait
    /// goes on.
    pub remote: bool,
    /// The remote refused the last move of the branch's lead ref, and whether
    /// that wait has ended.
    pub lead_ref: Option<bool>,
}
