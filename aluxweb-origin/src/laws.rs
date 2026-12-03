use crate::{OriginAlg, OriginExt as _, SchemeAlg, WebSchemeExt as _, WebSchemesAlg};
use alux_ext::ext;
use alux_laws::laws;
use anyhow::{Result, ensure};
use core::fmt::Debug;

/// States what every interpretation of schemes and origins preserves, for whichever schemes,
/// hosts, ports, and origins it is asked about.
#[ext(name = OriginLaws, defunc(via = laws))]
pub impl<This, Origin, Scheme> This
where
    This: OriginAlg<Origin = Origin, Scheme = Scheme> + SchemeAlg<Scheme = Scheme>,
    Origin: PartialEq + Debug,
    Scheme: Clone + PartialEq + Debug,
{
    /// Holds that a scheme is named by its name, and that letter case does not distinguish
    /// names.
    fn a_scheme_is_named_by_its_name_in_any_case(&self, scheme: &Scheme) -> Result<()> {
        let name = self.scheme_name(scheme);
        ensure!(self.scheme_named(&name).as_ref() == Some(scheme), "{scheme:?} is not named {name}");
        ensure!(self.scheme_named(&name.to_ascii_uppercase()).as_ref() == Some(scheme), "{name} is told by its case");
        Ok(())
    }

    /// Holds that a scheme's pair, when it has one, is another scheme, as secure, whose pair it
    /// is.
    fn a_pair_is_as_secure_and_pairs_back(&self, scheme: &Scheme) -> Result<()> {
        if let Some(paired) = self.scheme_paired(scheme) {
            ensure!(paired != *scheme, "{scheme:?} pairs with itself");
            ensure!(self.scheme_secure(&paired) == self.scheme_secure(scheme), "{scheme:?}'s pair is secure otherwise");
            ensure!(self.scheme_paired(&paired).as_ref() == Some(scheme), "{scheme:?}'s pair does not pair back");
        }
        Ok(())
    }

    /// Holds that an origin observes exactly the scheme, host, and port it was made of, so
    /// origins are equal exactly when the three are.
    fn an_origin_is_its_scheme_host_and_port(&self, placed: &(Scheme, String, u16)) -> Result<()> {
        let (scheme, host, port) = (&placed.0, placed.1.as_str(), placed.2);
        let origin = self.origin_make(scheme.clone(), host, port);
        ensure!(self.origin_scheme(&origin) == *scheme, "{origin:?} observes another scheme");
        ensure!(self.origin_host(&origin) == host, "{origin:?} observes another host");
        ensure!(self.origin_port(&origin) == port, "{origin:?} observes another port");
        ensure!(self.origin_make(scheme.clone(), host, port.wrapping_add(1)) != origin, "the port meant nothing");
        Ok(())
    }

    /// Holds that two schemes make different origins of the same host and port.
    fn the_scheme_distinguishes_origins(&self, placed: &(Scheme, Scheme, String, u16)) -> Result<()> {
        let (one, other, host, port) = (&placed.0, &placed.1, placed.2.as_str(), placed.3);
        if one != other {
            let (made, other_made) =
                (self.origin_make(one.clone(), host, port), self.origin_make(other.clone(), host, port));
            ensure!(made != other_made, "{one:?} and {other:?} made one origin");
        }
        Ok(())
    }

    /// Holds that the authority, and the origin as written, name the port exactly when it is not
    /// the scheme's own.
    fn the_schemes_own_port_goes_unwritten(&self, origin: &Origin) -> Result<()> {
        let named = format!(":{}", self.origin_port(origin));
        let own = self.origin_at_own_port(origin);
        ensure!(
            self.origin_authority(origin).ends_with(&named) != own,
            "{origin:?}'s authority names its port wrongly"
        );
        ensure!(self.origin_written(origin).ends_with(&named) != own, "{origin:?} is written with its port wrongly");
        Ok(())
    }

    /// Holds that reading what an origin writes gives the origin back, whatever the letter case,
    /// a trailing `/`, or its scheme's own port written out.
    fn an_origin_reads_back_from_what_it_writes(&self, origin: &Origin) -> Result<()> {
        let written = self.origin_written(origin);
        let mut texts = vec![written.clone(), written.to_ascii_uppercase(), format!("{written}/")];
        if self.origin_at_own_port(origin) {
            texts.push(format!("{written}:{}", self.origin_port(origin)));
        }
        for text in texts {
            ensure!(self.origin_read(&text).as_ref() == Some(origin), "{text} does not read as {origin:?}");
        }
        Ok(())
    }

    /// Holds that nothing but an origin is read: what it writes followed by a path, a query, or a
    /// fragment, with credentials before its host, or under a scheme nobody named.
    fn only_an_origin_is_read(&self, origin: &Origin) -> Result<()> {
        let written = self.origin_written(origin);
        let (scheme, authority) = written.split_once("://").unwrap_or_default();
        for text in [
            format!("{written}/rooms"),
            format!("{written}?x"),
            format!("{written}#x"),
            format!("{scheme}://someone@{authority}"),
            format!("{scheme}://{authority}:port"),
            format!("{scheme}://"),
            authority.to_owned(),
        ] {
            ensure!(self.origin_read(&text).is_none(), "{text} was read as an origin");
        }
        if self.scheme_named("unnamed").is_none() {
            ensure!(self.origin_read(&format!("unnamed://{authority}")).is_none(), "an unnamed scheme was read");
        }
        Ok(())
    }

    /// Holds that a URL's origin is what it is written with, whatever path, query, or fragment
    /// follows.
    fn a_url_names_its_origin(&self, origin: &Origin) -> Result<()> {
        let written = self.origin_written(origin);
        for url in [written.clone(), format!("{written}/rooms/1?x#y"), format!("{written}?x"), format!("{written}#x")] {
            ensure!(self.origin_of_url(&url).as_ref() == Some(origin), "{url} does not name {origin:?}");
        }
        let (scheme, authority) = written.split_once("://").unwrap_or_default();
        ensure!(self.origin_of_url(&format!("{scheme}://someone@{authority}/")).is_none(), "credentials named one");
        ensure!(self.origin_of_url(authority).is_none(), "a relative URL named an origin");
        Ok(())
    }

    /// Holds that under another scheme an origin keeps its host, and its port unless that was its
    /// scheme's own, which becomes the new scheme's own.
    fn another_scheme_keeps_the_host_and_a_named_port(&self, moved: &(Origin, Scheme)) -> Result<()> {
        let (origin, scheme) = (&moved.0, &moved.1);
        let host = self.origin_host(origin);
        let port =
            if self.origin_at_own_port(origin) { self.scheme_default_port(scheme) } else { self.origin_port(origin) };
        let moved = self.origin_with_scheme(origin, scheme.clone());
        ensure!(moved == self.origin_make(scheme.clone(), &host, port), "{origin:?} under {scheme:?} is {moved:?}");
        Ok(())
    }
}

/// States what an interpretation that names the web's schemes preserves of them.
#[ext(name = WebSchemesLaws, defunc(via = laws))]
pub impl<This, Scheme> This
where
    This: WebSchemesAlg<Scheme = Scheme> + SchemeAlg<Scheme = Scheme>,
    Scheme: PartialEq + Debug,
{
    /// Holds that the web's four schemes are told apart, named `http`, `https`, `ws`, and `wss`,
    /// secure at 443 over TLS and in the clear at 80, HTTP paired with WebSocket.
    fn the_web_schemes_are_as_the_web_says(&self) -> Result<()> {
        let (http, https, ws, wss) = (self.scheme_http(), self.scheme_https(), self.scheme_ws(), self.scheme_wss());
        for (scheme, name, secure, paired) in [
            (&http, "http", false, &ws),
            (&https, "https", true, &wss),
            (&ws, "ws", false, &http),
            (&wss, "wss", true, &https),
        ] {
            ensure!(self.scheme_name(scheme) == name, "{scheme:?} is not named {name}");
            ensure!(self.scheme_secure(scheme) == secure, "{name} is secure otherwise");
            ensure!(self.scheme_default_port(scheme) == if secure { 443 } else { 80 }, "{name} takes another port");
            ensure!(self.scheme_paired(scheme).as_ref() == Some(paired), "{name} pairs otherwise");
        }
        ensure!(self.scheme_is_http(&https) && !self.scheme_is_http(&ws), "HTTP's schemes are told otherwise");
        ensure!(self.scheme_is_websocket(&wss) && !self.scheme_is_websocket(&http), "WebSocket's are told otherwise");
        ensure!(
            self.scheme_http_over(true) == https && self.scheme_http_over(false) == http,
            "HTTP over TLS is otherwise"
        );
        Ok(())
    }
}
