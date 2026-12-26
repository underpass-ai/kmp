/// Which rule chose a lexical-bridge table, so a message can say which one it
/// means and a caller can treat a named table more strictly than a found one.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LexicalBridgeOrigin {
    /// Named by an operator through `KMP_LEXICAL_BRIDGE`.
    Named,
    /// Installed beside one store, or in a server's data directory.
    Store,
    /// Installed once for the machine, shared by every store.
    Machine,
}
