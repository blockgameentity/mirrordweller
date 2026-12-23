//! Where a dragged column lands.

/// The index the column at `from` belongs at once dragged `dx` points sideways,
/// given every column's width and the gap between them. A column takes a
/// neighbour's place once it is past the neighbour's middle.
pub fn drop_index(widths: &[f32], gap: f32, from: usize, dx: f32) -> usize {
    if from >= widths.len() {
        return from;
    }
    let beyond: Vec<usize> = if dx > 0.0 {
        (from + 1..widths.len()).collect()
    } else {
        (0..from).rev().collect()
    };
    let mut travelled = 0.0;
    let mut target = from;
    for other in beyond {
        if dx.abs() < travelled + gap + widths[other] / 2.0 {
            break;
        }
        travelled += gap + widths[other];
        target = other;
    }
    target
}

/// Moves the entry at `from` to `to`; false when nothing moves.
pub fn moved<T>(list: &mut Vec<T>, from: usize, to: usize) -> bool {
    if from >= list.len() || to >= list.len() || from == to {
        return false;
    }
    let entry = list.remove(from);
    list.insert(to, entry);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_column_lands_past_the_middle_it_crossed() {
        let widths = [300.0, 200.0, 400.0];
        assert_eq!(drop_index(&widths, 10.0, 0, 100.0), 0);
        assert_eq!(drop_index(&widths, 10.0, 0, 120.0), 1);
        assert_eq!(drop_index(&widths, 10.0, 0, 420.0), 2);
        assert_eq!(drop_index(&widths, 10.0, 2, -120.0), 1);
        assert_eq!(drop_index(&widths, 10.0, 2, -900.0), 0);
        assert_eq!(drop_index(&widths, 10.0, 9, 900.0), 9);
    }

    #[test]
    fn moving_keeps_the_others_in_order() {
        let mut list = vec!['a', 'b', 'c'];
        assert!(moved(&mut list, 0, 2));
        assert_eq!(list, ['b', 'c', 'a']);
        assert!(!moved(&mut list, 1, 1));
        assert!(!moved(&mut list, 3, 0));
    }
}
