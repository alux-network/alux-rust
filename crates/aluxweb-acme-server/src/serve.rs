use crate::HttpEvidence;
use alux_http::HttpProgramExt as _;
use alux_http_direct::DirectHandlerImpl;
use alux_http_hyper::{HyperAnswer, HyperRoute};
use aluxweb_acme_http::{AcmeHttpApiExt as _, AcmeServer};
use bytes::Bytes;
use http_body_util::{BodyExt as _, Full};
use hyper::body::Incoming;
use hyper::header::CONTENT_TYPE;
use hyper::service::service_fn;
use hyper::{Request, Response};
use hyper_util::rt::{TokioExecutor, TokioIo};
use hyper_util::server::conn::auto::Builder;
use std::convert::Infallible;
use std::sync::Arc;
use tokio::net::TcpListener;

/// Names the path the authority's root certificate is served at, for trust stores to fetch.
pub const ROOT_PATH: &str = "/root.pem";

/// Serves the authority's ACME surface on `listener`, and its root certificate at [`ROOT_PATH`].
pub async fn acme_serve(listener: TcpListener, server: Arc<AcmeServer<HttpEvidence>>) {
    let compiler = DirectHandlerImpl::from_shared(Arc::clone(&server));
    let route = HyperRoute::new(compiler.compile_http(compiler.acme_http_api::<AcmeServer<HttpEvidence>>()));
    let root = Bytes::from(server.authority_pem());
    loop {
        let Ok((stream, _)) = listener.accept().await else { continue };
        let (route, root) = (route.clone(), root.clone());
        tokio::spawn(async move {
            let service = service_fn(move |request: Request<Incoming>| {
                let (route, root) = (route.clone(), root.clone());
                async move {
                    if request.uri().path() == ROOT_PATH {
                        return Ok::<_, Infallible>(root_answer(root));
                    }
                    Ok(route.answer(request).await)
                }
            });
            if let Err(failure) =
                Builder::new(TokioExecutor::new()).serve_connection(TokioIo::new(stream), service).await
            {
                tracing::debug!("an ACME connection ended: {failure}");
            }
        });
    }
}

fn root_answer(root: Bytes) -> HyperAnswer {
    let mut response = Response::new(Full::new(root).map_err(|never| match never {}).boxed_unsync());
    response.headers_mut().insert(CONTENT_TYPE, "application/x-pem-file".parse().expect("a content type"));
    response
}
