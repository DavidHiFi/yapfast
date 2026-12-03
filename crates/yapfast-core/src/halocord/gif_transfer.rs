//! GIF transfer's merge: favourite GIFs read from a file join the account's.

use crate::chat::FavoriteGif;

/// Adds `incoming` after `kept`, in the order given, as newer than all of
/// them. A page `kept` has already, one that comes twice, and one with no
/// picture are left out. How many it added.
pub fn merge(kept: &mut Vec<FavoriteGif>, incoming: Vec<FavoriteGif>) -> usize {
    let mut order = kept
        .iter()
        .map(|favorite| favorite.order)
        .max()
        .unwrap_or(0);
    let mut added = 0;
    for mut favorite in incoming {
        let known = kept.iter().any(|have| have.url == favorite.url);
        if favorite.url.is_empty() || favorite.src.is_empty() || known {
            continue;
        }
        order += 1;
        favorite.order = order;
        kept.push(favorite);
        added += 1;
    }
    added
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gif(name: &str, order: u32) -> FavoriteGif {
        FavoriteGif {
            url: format!("https://klipy.com/gifs/{name}"),
            src: format!("https://static.klipy.com/{name}.webp"),
            order,
            ..Default::default()
        }
    }

    #[test]
    fn halocord_gif_transfer_adds_new_pages_after_the_kept_ones() {
        let mut kept = vec![gif("old", 4)];
        let added = merge(
            &mut kept,
            vec![
                gif("old", 1),
                gif("one", 9),
                gif("one", 10),
                FavoriteGif {
                    src: String::new(),
                    ..gif("blank", 2)
                },
                gif("two", 3),
            ],
        );
        assert_eq!(added, 2);
        let names: Vec<_> = kept
            .iter()
            .map(|favorite| (&*favorite.url, favorite.order))
            .collect();
        assert_eq!(
            names,
            [
                ("https://klipy.com/gifs/old", 4),
                ("https://klipy.com/gifs/one", 5),
                ("https://klipy.com/gifs/two", 6),
            ]
        );
        assert_eq!(merge(&mut kept, vec![gif("one", 1)]), 0);
    }
}
