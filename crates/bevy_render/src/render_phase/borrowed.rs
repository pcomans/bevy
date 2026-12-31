use std::any::{Any, TypeId};
#[derive(Default)]
pub(super) struct Borrowed<'a> {
    owner: usize,
    entries: [Option<(TypeId, Option<&'a (dyn Any + Send + Sync)>)>; 16],
}
impl<'a> Borrowed<'a> {
    #[inline(always)]
    pub(super) fn get<T: Any + Send + Sync>(
        &mut self,
        owner: usize,
        slot: usize,
        fetch: impl FnOnce() -> Option<&'a T>,
    ) -> Option<&'a T> {
        if self.owner != owner {
            self.owner = owner;
            self.entries.fill(None);
        }
        let key = TypeId::of::<T>();
        if let Some((t, value)) = self.entries[slot]
            && t == key
        {
            return value.map(|v| v.downcast_ref::<T>().unwrap());
        }
        let value = fetch();
        self.entries[slot] = Some((key, value.map(|v| v as &(dyn Any + Send + Sync))));
        value
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn once_per_slot_and_world_including_unavailable_resources() {
        let mut c = Borrowed::default();
        let a = 43u32;
        let b = 72u32;
        assert_eq!(c.get(1, 2, || Some(&a)), Some(&a));
        assert_eq!(c.get::<u32>(1, 2, || panic!("read twice")), Some(&a));
        assert_eq!(c.get::<u32>(1, 3, || None), None);
        assert_eq!(c.get::<u32>(1, 3, || panic!("checked twice")), None);
        assert_eq!(c.get(2, 2, || Some(&b)), Some(&b));
        assert_eq!(c.get(2, 3, || Some(&a)), Some(&a));
        assert_eq!(c.get(2, 3, || Some(&true)), Some(&true));
    }
}
