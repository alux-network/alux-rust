use crate::{CrossSiteExt, Sender, SenderAlg, SiteOriginExt, SiteOriginsAlg};
use alux_ext::ext;
use alux_laws::laws;
use anyhow::{Result, ensure};
use core::fmt::Debug;

/// How another site's page is told apart, and a site answered at its own origin, over any
/// interpreter of senders and site origins.
#[ext(name = CrossSiteLaws, defunc(via = laws))]
pub impl<This, Request, Site, Origin> This
where
    This: SenderAlg<Request = Request, Site = Site, Origin = Origin> + SiteOriginsAlg<Site = Site, Origin = Origin>,
    Origin: PartialEq + Debug,
{
    /// A request that only reads is never cross-site, whoever sent it.
    fn reading_is_never_cross_site(&self, Reading(request): &Reading<Request>) -> Result<()> {
        ensure!(!self.arrival_acts(request), "the request acts");
        ensure!(!self.sent_cross_site(request), "a request that reads was cross-site");
        Ok(())
    }

    /// A form body that acts is cross-site, whoever sent it.
    fn a_form_body_that_acts_is_cross_site(&self, ActingForm(request): &ActingForm<Request>) -> Result<()> {
        ensure!(self.arrival_acts(request) && self.arrival_form_only(request), "the request is no acting form");
        ensure!(self.sent_cross_site(request), "an acting form was not cross-site");
        Ok(())
    }

    /// A request that acts, sent by the site itself or by no page, is not cross-site,
    /// and one sent from another origin is unless it is the site's own or one the site allows.
    fn acting_from_another_origin_is_cross_site_unless_own_or_allowed(
        &self,
        Acting(request): &Acting<Request>,
    ) -> Result<()> {
        ensure!(self.arrival_acts(request) && !self.arrival_form_only(request), "the request is no acting call");
        let site = self.arrival_site(request);
        let expected = match self.arrival_sender(request) {
            Sender::Nobody | Sender::Itself => false,
            Sender::Elsewhere(None) => true,
            Sender::Elsewhere(Some(origin)) => {
                self.site_own_origin(&site).as_ref() != Some(&origin) && !self.site_origin_allowed(&site, &origin)
            }
        };
        ensure!(self.sent_cross_site(request) == expected, "a sender was told apart otherwise than its origin says");
        Ok(())
    }

    /// A request is answered at the origin its site is configured with, and served
    /// only when it has one.
    fn a_request_is_answered_at_its_sites_configured_origin(&self, AtSite(request): &AtSite<Request>) -> Result<()> {
        let configured = self.site_own_origin(&self.arrival_site(request));
        ensure!(self.arrival_served_at(request) == configured.is_some(), "a site was served without its origin");
        ensure!(self.arrival_origin(request) == configured, "a request was answered at an origin it named");
        Ok(())
    }
}

/// A request that only reads.
#[derive(Clone, Debug)]
pub struct Reading<Request>(pub Request);

/// A request whose form body acts.
#[derive(Clone, Debug)]
pub struct ActingForm<Request>(pub Request);

/// A request that acts.
#[derive(Clone, Debug)]
pub struct Acting<Request>(pub Request);

/// A request at any site.
#[derive(Clone, Debug)]
pub struct AtSite<Request>(pub Request);
