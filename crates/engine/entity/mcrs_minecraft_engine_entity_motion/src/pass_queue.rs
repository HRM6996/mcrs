use bevy_utils::Parallel;

pub(crate) struct PassQueue<T: Send> {
    lists: Parallel<Vec<T>>,
    queued: usize,
}

impl<T: Send> Default for PassQueue<T> {
    fn default() -> Self {
        Self {
            lists: Parallel::default(),
            queued: 0,
        }
    }
}

impl<T: Send> PassQueue<T> {
    pub(crate) fn push(&self, item: T) {
        self.lists.scope(|list| list.push(item));
    }

    pub(crate) fn count(&mut self) {
        self.queued = self.lists.iter_mut().map(|list| list.len()).sum();
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.queued == 0
    }

    pub(crate) fn drain(&mut self) -> impl Iterator<Item = T> {
        self.queued = 0;
        self.lists.iter_mut().flat_map(|list| list.drain(..))
    }
}
