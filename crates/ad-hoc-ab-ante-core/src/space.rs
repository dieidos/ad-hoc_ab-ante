//! Namespaces.
//!
//! The space is the protocol's **only notion of extent**: it files, and it sequences.
//!
//! ⚠️ Do not confuse it with the destination: the space says **where a contribution is filed**, the
//! audience says **whom it addresses**. The word "scope" was removed from the corpus because it
//! covered both — *two objects under a single word*.

/// A space, as the grammar `<product>.<genre>[:<qualifier>]` describes it.
///
/// **An unknown space is filed, not rejected.** *A grammar that refuses what it does not know turns
/// a convention into a lock, and the first product to arrive breaks.*
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Space {
    /// A space conforming to the grammar.
    Known {
        /// The product prefix, registered in `spec/04-spaces.md`.
        product: String,
        /// The genre of contribution, in the product's own vocabulary.
        genre: String,
        /// The qualifier, optional: the entity, the actor, the layer.
        qualifier: Option<String>,
    },
    /// Everything else — kept **as is**, never rejected.
    ///
    /// This is where the spaces of a product not yet known land, along with the default value
    /// inherited from the contract.
    Foreign(String),
}

impl Space {
    /// Parses a space. **Never returns an error.**
    pub fn parse(s: &str) -> Space {
        let well_formed = |t: &str| {
            !t.is_empty()
                && t.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        };
        // The qualifier admits levels, separated by `:`. **Its structure belongs to whoever
        // targets**: the protocol requires that no level be empty, and nothing more. A consumer
        // filing by folder then by actor does not have to ask permission.
        let well_formed_qualifier = |q: &str| !q.is_empty() && q.split(':').all(well_formed);
        let (before, qualifier) = match s.split_once(':') {
            Some((a, q)) => (a, Some(q)),
            None => (s, None),
        };
        let Some((product, genre)) = before.split_once('.') else {
            return Space::Foreign(s.to_string());
        };
        // Explicit form: `is_none_or` exists only from Rust 1.82 onwards, and this crate declares
        // 1.75 — a consumer must not have to raise its version for us.
        let qualifier_ok = match qualifier {
            Some(q) => well_formed_qualifier(q),
            None => true,
        };
        if well_formed(product) && well_formed(genre) && qualifier_ok {
            Space::Known {
                product: product.to_string(),
                genre: genre.to_string(),
                qualifier: qualifier.map(str::to_string),
            }
        } else {
            Space::Foreign(s.to_string())
        }
    }

    /// Yields the space in its textual form, as it will cross.
    pub fn as_text(&self) -> String {
        match self {
            Space::Known {
                product,
                genre,
                qualifier: Some(q),
            } => format!("{product}.{genre}:{q}"),
            Space::Known {
                product,
                genre,
                qualifier: None,
            } => format!("{product}.{genre}"),
            Space::Foreign(s) => s.clone(),
        }
    }

    /// True if the space belongs to the protocol itself.
    ///
    /// The protocol **reserves** these spaces; it never **emits** into them. A consumer receiving
    /// nothing there must say so on screen, never replace it with the nearest measure.
    pub fn is_protocol(&self) -> bool {
        matches!(self, Space::Known { product, .. } if product == "ab-ante")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ⛳ `lms.tient:barrage` belongs to a PRODUCT: it stays in the language of whoever writes it
    //    (A26, the only point of A26 that survives). `test.thing` is the shared golden case's
    //    input, and it was French until A188.
    //
    // ⛔ This note said the opposite, with its reason: *changing it would rewrite every golden
    //    digest and force three ports to re-copy, for no meaning gained.* The owner settled the
    //    other way, knowing that price. The note is rewritten rather than erased — *an
    //    arbitration is corrected by writing, never by erasing* (A183).

    #[test]
    fn a_well_formed_space_parses() {
        let s = Space::parse("lms.tient:barrage");
        assert_eq!(
            s,
            Space::Known {
                product: "lms".into(),
                genre: "tient".into(),
                qualifier: Some("barrage".into())
            }
        );
        assert_eq!(s.as_text(), "lms.tient:barrage");
    }

    #[test]
    fn the_qualifier_admits_levels() {
        // A consumer files by folder then by actor: that is its own business.
        let s = Space::parse("bpm.vision:un-workflow:un-acteur");
        assert_eq!(
            s,
            Space::Known {
                product: "bpm".into(),
                genre: "vision".into(),
                qualifier: Some("un-workflow:un-acteur".into())
            }
        );
        assert_eq!(s.as_text(), "bpm.vision:un-workflow:un-acteur");
    }

    #[test]
    fn an_empty_level_is_not_a_level() {
        assert!(matches!(Space::parse("bpm.vision:a::b"), Space::Foreign(_)));
        assert!(matches!(Space::parse("bpm.vision:"), Space::Foreign(_)));
    }

    #[test]
    fn the_qualifier_is_optional() {
        assert_eq!(Space::parse("bpm.arbitrage").as_text(), "bpm.arbitrage");
    }

    #[test]
    fn an_unknown_space_is_filed_never_rejected() {
        // The default inherited from the contract, which no product uses.
        assert_eq!(Space::parse("public"), Space::Foreign("public".into()));
        // A product that did not exist when this code was written.
        assert_eq!(
            Space::parse("Inconnu.CHOSE"),
            Space::Foreign("Inconnu.CHOSE".into())
        );
        // And it comes back out untouched: nothing is lost.
        assert_eq!(Space::parse("n'importe quoi").as_text(), "n'importe quoi");
    }

    #[test]
    fn the_protocol_recognises_its_own_spaces() {
        assert!(Space::parse("ab-ante.rule:reinforced").is_protocol());
        assert!(!Space::parse("lms.tient:barrage").is_protocol());
        assert!(!Space::parse("public").is_protocol());
    }
}
