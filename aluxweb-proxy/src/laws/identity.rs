use super::Remade;
use crate::{HeadersAlg, IdentityExt, User};
use alux_ext::ext;
use alux_laws::laws;
use aluxweb_encoding::PercentAlg;
use anyhow::{Result, ensure};

/// What stating who a request acts as must do, over any interpreter of headers.
#[ext(name = IdentityLaws, defunc(via = laws))]
pub impl<This, Request> This
where
    This: HeadersAlg<Request = Request> + PercentAlg,
{
    /// The service reads exactly who the gate stated, whatever the request stated before.
    fn the_service_reads_who_the_gate_stated(&self, stating: &Stating<Request>) -> Result<()> {
        let mut request = (stating.request)();
        self.identity_state(&mut request, &stating.user);
        ensure!(self.identity_read(&request).as_ref() == Some(&stating.user), "the service read someone else");
        Ok(())
    }

    /// A forgotten identity leaves nothing stated.
    fn forgetting_leaves_no_identity(&self, Remade(request): &Remade<Request>) -> Result<()> {
        let mut request = request();
        self.identity_forget(&mut request);
        ensure!(!self.identity_stated(&request), "a forgotten identity is still stated");
        ensure!(self.identity_read(&request).is_none(), "a forgotten identity is still read");
        Ok(())
    }
}

/// A request, and who the gate states it acts as.
#[derive(Clone, Debug)]
pub struct Stating<Request> {
    /// Makes the request, whatever it states already.
    pub request: fn() -> Request,
    /// Who the gate states.
    pub user: User,
}
