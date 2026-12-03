//! Holds two plain interpreters of senders and site origins to the laws: requests in text, where
//! `chat.example` is reached at `https://chat.example` and lets `https://app.example` act and
//! `other.example` allows nothing, and requests in numbers.

use alux_laws_check::SubjectLawsExt as _;
use aluxweb_proxy::{Acting, ActingForm, AtSite, Reading, Sender, SenderAlg, SiteOriginsAlg, cross_site_laws};

#[derive(Debug)]
struct Sent {
    site: &'static str,
    acts: bool,
    form: bool,
    sender: Sender<&'static str>,
}

struct Pages;

impl SenderAlg for Pages {
    type Request = Sent;
    type Site = &'static str;
    type Origin = &'static str;

    fn arrival_site(&self, request: &Sent) -> &'static str {
        request.site
    }

    fn arrival_acts(&self, request: &Sent) -> bool {
        request.acts
    }

    fn arrival_form_only(&self, request: &Sent) -> bool {
        request.form
    }

    fn arrival_sender(&self, request: &Sent) -> Sender<&'static str> {
        request.sender.clone()
    }
}

impl SiteOriginsAlg for Pages {
    type Site = &'static str;
    type Origin = &'static str;

    fn site_own_origin(&self, site: &&'static str) -> Option<&'static str> {
        match *site {
            "chat.example" => Some("https://chat.example"),
            "other.example" => Some("https://other.example"),
            _ => None,
        }
    }

    fn site_origin_allowed(&self, site: &&'static str, origin: &&'static str) -> bool {
        (*site, *origin) == ("chat.example", "https://app.example")
    }
}

/// Sites below 100 are reached at origin `10 * site`, and each allows the origin one above its own.
struct Numbers;

impl SenderAlg for Numbers {
    type Request = (u32, bool, bool, Sender<u32>);
    type Site = u32;
    type Origin = u32;

    fn arrival_site(&self, request: &Self::Request) -> u32 {
        request.0
    }

    fn arrival_acts(&self, request: &Self::Request) -> bool {
        request.1
    }

    fn arrival_form_only(&self, request: &Self::Request) -> bool {
        request.2
    }

    fn arrival_sender(&self, request: &Self::Request) -> Sender<u32> {
        request.3.clone()
    }
}

impl SiteOriginsAlg for Numbers {
    type Site = u32;
    type Origin = u32;

    fn site_own_origin(&self, site: &u32) -> Option<u32> {
        (*site < 100).then_some(site * 10)
    }

    fn site_origin_allowed(&self, site: &u32, origin: &u32) -> bool {
        *origin == site * 10 + 1
    }
}

fn sent(site: &'static str, acts: bool, form: bool, sender: Sender<&'static str>) -> Sent {
    Sent { site, acts, form, sender }
}

#[test]
fn pages_obey_the_cross_site_laws() {
    (|| Pages)
        .check()
        .input(Reading(sent("chat.example", false, false, Sender::Nobody)))
        .input(Reading(sent("chat.example", false, true, Sender::Itself)))
        .input(Reading(sent("chat.example", false, false, Sender::Elsewhere(None))))
        .input(Reading(sent("chat.example", false, false, Sender::Elsewhere(Some("https://evil.example")))))
        .input(ActingForm(sent("chat.example", true, true, Sender::Nobody)))
        .input(ActingForm(sent("chat.example", true, true, Sender::Itself)))
        .input(ActingForm(sent("chat.example", true, true, Sender::Elsewhere(Some("https://app.example")))))
        .input(Acting(sent("chat.example", true, false, Sender::Nobody)))
        .input(Acting(sent("chat.example", true, false, Sender::Itself)))
        .input(Acting(sent("chat.example", true, false, Sender::Elsewhere(Some("https://app.example")))))
        .input(Acting(sent("chat.example", true, false, Sender::Elsewhere(Some("https://evil.example")))))
        .input(Acting(sent("chat.example", true, false, Sender::Elsewhere(Some("http://app.example")))))
        .input(Acting(sent("other.example", true, false, Sender::Elsewhere(Some("https://app.example")))))
        .input(Acting(sent("chat.example", true, false, Sender::Elsewhere(None))))
        .input(Acting(sent("chat.example", true, false, Sender::Elsewhere(Some("https://chat.example")))))
        .input(Acting(sent("other.example", true, false, Sender::Elsewhere(Some("https://chat.example")))))
        .input(AtSite(sent("chat.example", false, false, Sender::Nobody)))
        .input(AtSite(sent("rebound.example", false, false, Sender::Nobody)))
        .obeys(cross_site_laws());
}

#[test]
fn numbers_obey_the_cross_site_laws() {
    (|| Numbers)
        .check()
        .input(Reading((3_u32, false, true, Sender::<u32>::Elsewhere(None))))
        .input(ActingForm((3_u32, true, true, Sender::<u32>::Itself)))
        .input(Acting((3_u32, true, false, Sender::Elsewhere(Some(30_u32)))))
        .input(Acting((3_u32, true, false, Sender::Elsewhere(Some(31_u32)))))
        .input(Acting((3_u32, true, false, Sender::Elsewhere(Some(40_u32)))))
        .input(Acting((300_u32, true, false, Sender::Elsewhere(Some(3000_u32)))))
        .input(AtSite((3_u32, false, false, Sender::<u32>::Nobody)))
        .input(AtSite((300_u32, false, false, Sender::<u32>::Nobody)))
        .obeys(cross_site_laws());
}
