//! The address of one view. The viewer's page shows the default view unless
//! its own address names another, so a link to a named view carries the name
//! from the invitation, through the capability exchange, to the page.

use crate::http::percent_encode;
use crate::view::domain::DEFAULT_VIEW_ID;

/// The parameter the page reads its view from.
pub(crate) const VIEW_PARAM: &str = "view";

/// `viewer_url` as a link that opens `view_id`. The default view needs no
/// name, so its link is the viewer's own.
pub fn view_link(viewer_url: &str, view_id: &str) -> String {
    if view_id.trim().is_empty() || view_id == DEFAULT_VIEW_ID {
        return viewer_url.to_string();
    }
    let separator = if viewer_url.contains('?') { '&' } else { '?' };
    format!(
        "{viewer_url}{separator}{VIEW_PARAM}={}",
        percent_encode(view_id)
    )
}

#[cfg(test)]
mod tests {
    use super::view_link;

    #[test]
    fn a_link_names_its_view_unless_it_is_the_default_one() {
        let invitation = "http://127.0.0.1:7317/?k=abc";
        assert_eq!(view_link(invitation, "default"), invitation);
        assert_eq!(view_link(invitation, " "), invitation);
        assert_eq!(
            view_link(invitation, "review"),
            "http://127.0.0.1:7317/?k=abc&view=review"
        );
        assert_eq!(view_link("/", "a b&k=1\r\n"), "/?view=a%20b%26k%3D1%0D%0A");
    }
}
