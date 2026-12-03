/// Interprets a WebSocket surface: its endpoints, each an operation at a path, and how routes
/// compose. A surface is a term over this algebra, so every interpreter has it as a method.
pub trait WebSocketRouteAlg<Operation> {
    /// Chooses the interpreter's composed route representation.
    type Route;

    /// Starts an empty route, the neutral one for merging.
    fn websocket_initial(&self) -> Self::Route;

    /// Joins two routes.
    fn websocket_merge(&self, left: Self::Route, right: Self::Route) -> Self::Route;

    /// Declares the operation as an endpoint at the path.
    fn websocket_at(&self, path: String, operation: Operation) -> Self::Route;
}
