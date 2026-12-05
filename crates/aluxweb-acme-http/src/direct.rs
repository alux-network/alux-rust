use crate::{AcmeHttpApiExt as _, AcmeServeAlg, AcmeTransport};
use alux_http::{HttpMethod, HttpProgramExt as _};
use alux_http_direct::{DirectHandlerImpl, DirectRequest, DirectResponse, DirectRoute};
use std::io;
use std::sync::Arc;
use tokio::runtime::{Builder, Runtime};

/// Carries a client's requests to an ACME surface in the same process: the
/// [`acme_http_api`](crate::AcmeHttpApiExt::acme_http_api) program over `alux-http-direct`, served
/// at `base`.
pub struct AcmeDirect {
    base: String,
    route: DirectRoute,
    runtime: Runtime,
}

impl AcmeDirect {
    /// Serves the context's surface at `base`, the URL its directory names resources under.
    ///
    /// # Errors
    /// Fails when no runtime can be started to answer on.
    pub fn new<Context>(context: Arc<Context>, base: &str) -> io::Result<Self>
    where
        Context: AcmeServeAlg + Send + Sync + 'static,
    {
        let compiler = DirectHandlerImpl::from_shared(context);
        let route = compiler.compile_http(compiler.acme_http_api::<Context>());
        let runtime = Builder::new_current_thread().build()?;
        Ok(Self { base: base.trim_end_matches('/').to_owned(), route, runtime })
    }
}

impl AcmeTransport for AcmeDirect {
    fn exchange(&self, method: HttpMethod, url: &str, body: Vec<u8>) -> Result<DirectResponse, String> {
        let path = url.strip_prefix(&self.base).ok_or_else(|| format!("{url} is not served here"))?;
        let request = DirectRequest::new(method, path).with_body(body);
        Ok(self.runtime.block_on(self.route.answer(request)))
    }
}
