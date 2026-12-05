use std::borrow::Borrow;
use std::ops::{Add, Sub};

#[derive(Clone)]
pub enum SelectMessage<T: PartialEq + Clone> {
    Next,
    Previous,
    Item(T)
}

impl<T: PartialEq + Clone> SelectMessage<T> {
    pub(crate) fn select_inner<'a, B: Borrow<T>, I: IntoIterator<Item = B>>(
        &self,
        current: Option<B>,
        current_index: Option<usize>,
        collection: I
    ) -> Option<(usize, B)> {
        let collection: Vec<B> = collection.into_iter().collect();

        if collection.is_empty() {
            return None;
        }

        let current_index = current_index.or(current.and_then(|current|
            collection
            .iter()
            .position(|example| example.borrow() == current.borrow())
        )).map(|current| current as isize);

        let select_pos = match &self {
            SelectMessage::Next => {
                current_index.map(|current|
                    current.add(1)
                ).unwrap_or_default()
            },
            SelectMessage::Previous => {
                current_index.map(|current|
                    current.sub(1)
                ).unwrap_or_default()
            },
            SelectMessage::Item(target) => {
                let target_index = collection
                    .iter()
                    .position(|example| example.borrow() == target)
                    .map(|pos| pos as isize);

                target_index.or(current_index)?
            }
        }.rem_euclid(collection.len() as isize) as usize;

        collection.into_iter()
            .nth(select_pos)
            .map(|item| (select_pos, item))
    }

    pub(crate) fn select<'a, B: Borrow<T>, I: IntoIterator<Item = B>>(
        &self,
        current: Option<B>,
        collection: I
    ) -> Option<B> {
        self.select_inner(current, None, collection).map(|(_, item)| item)
    }

    pub(crate) fn select_index<'a, B: Borrow<T>, I: IntoIterator<Item = B>>(
        &self,
        current_index: Option<usize>,
        collection: I
    ) -> Option<usize> {
        self.select_inner(None, current_index, collection).map(|(index, _)| index)
    }
}