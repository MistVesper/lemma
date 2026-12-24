use lemma_core::wire;
use lemma_exec::tool::HostDirectoryList;

pub(crate) fn directory_list(list: HostDirectoryList) -> wire::ListDirectoriesReply {
    let entries = list.entries.into_iter();
    wire::ListDirectoriesReply {
        current: list.current,
        parent: list.parent,
        entries: entries
            .map(|entry| wire::DirectoryEntry {
                name: entry.name,
                path: entry.path,
            })
            .collect(),
    }
}
