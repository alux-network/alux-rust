use alux_ext::ext;

/// Says which page sent a request, as the browser that sent it says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sender<Origin> {
    /// No page: a person typed the address or followed a bookmark, or no browser sent it, such as
    /// a terminal.
    Nobody,
    /// A page the site itself served.
    Itself,
    /// A page another origin served, the origin when the browser named it.
    Elsewhere(Option<Origin>),
}

/// Reads from a request what deciding whether another site's page sent it needs.
pub trait SenderAlg {
    /// A request as it arrived.
    type Request;
    /// A site the gate serves, such as a host.
    type Site;
    /// Where a page was served from: its scheme, host, and port.
    type Origin;

    /// Returns the site the request reached.
    fn arrival_site(&self, request: &Self::Request) -> Self::Site;

    /// Tells whether the request acts for whoever sent it: changes something, or opens a session
    /// that does, such as a WebSocket or a feed of live changes; reading a page does not.
    fn arrival_acts(&self, request: &Self::Request) -> bool;

    /// Tells whether the request carries a body only a page's form sends, which nothing the gate
    /// fronts takes.
    fn arrival_form_only(&self, request: &Self::Request) -> bool;

    /// Returns which page sent the request.
    fn arrival_sender(&self, request: &Self::Request) -> Sender<Self::Origin>;
}

/// States a site's origins: the one people reach it at, and the other origins whose pages it lets
/// act for whoever uses them, such as its own application served elsewhere, none unless it names
/// them. Both are configuration, never what a request says.
pub trait SiteOriginsAlg {
    /// A site the gate serves, such as a host.
    type Site;
    /// Where a page was served from: its scheme, host, and port.
    type Origin;

    /// Returns the origin people reach the site at, such as `https://chat.example`, from which
    /// whether it is reached over TLS, and the host passkeys and sessions belong to, follow; none
    /// when the gate serves nothing at the site.
    fn site_own_origin(&self, site: &Self::Site) -> Option<Self::Origin>;

    /// Tells whether the site lets the origin's pages act for whoever uses them: exactly that
    /// origin, never another sharing its site.
    fn site_origin_allowed(&self, site: &Self::Site, origin: &Self::Origin) -> bool;
}

/// Derives where a request arrived from the site it reached, as configured: the origin it is
/// answered at, and whether the gate serves it at all. An interpreter answers
/// [`ArrivalAlg::arrival_served`](crate::ArrivalAlg) with [`SiteOriginExt::arrival_served_at`],
/// and builds the origin passkeys are checked against, the host sessions belong to, and whether
/// cookies are `Secure` from [`SiteOriginExt::arrival_origin`], never from `Host` or
/// `X-Forwarded-Proto`.
#[ext(name = SiteOriginExt)]
pub impl<This, Request, Site, Origin> This
where
    This: SenderAlg<Request = Request, Site = Site, Origin = Origin> + SiteOriginsAlg<Site = Site, Origin = Origin>,
{
    /// Returns the origin the site the request reached is reached at; none when the gate serves
    /// nothing there, so a request naming a host no site has is answered as nothing there.
    fn arrival_origin(&self, request: &Request) -> Option<Origin> {
        self.site_own_origin(&self.arrival_site(request))
    }

    /// Tells whether the gate serves the site the request reached.
    fn arrival_served_at(&self, request: &Request) -> bool {
        self.arrival_origin(request).is_some()
    }
}

/// Derives whether another site's page sent a request that acts: a form's body always is, a page
/// the site served or no page never is, a page from the site's own origin never is, and any other
/// page is unless the site allows its origin. An interpreter answers
/// [`ArrivalAlg::arrival_cross_site`](crate::ArrivalAlg) with it.
#[ext(name = CrossSiteExt)]
pub impl<This, Request, Site, Origin> This
where
    This: SenderAlg<Request = Request, Site = Site, Origin = Origin> + SiteOriginsAlg<Site = Site, Origin = Origin>,
    Origin: PartialEq,
{
    /// Tells whether the request acts for another site's page the site it reached does not allow.
    fn sent_cross_site(&self, request: &Request) -> bool {
        if !self.arrival_acts(request) {
            return false;
        }
        if self.arrival_form_only(request) {
            return true;
        }
        match self.arrival_sender(request) {
            Sender::Nobody | Sender::Itself => false,
            Sender::Elsewhere(None) => true,
            Sender::Elsewhere(Some(origin)) => {
                let site = self.arrival_site(request);
                self.site_own_origin(&site).as_ref() != Some(&origin) && !self.site_origin_allowed(&site, &origin)
            }
        }
    }
}
