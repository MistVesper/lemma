use lemma_core::wire::{
    BlockDelta, ContentBlock, StepStart, ThinkingBlock, WebSearchBlock, WebSearchStart,
};

/// The reply the model is writing.
#[derive(Debug)]
pub(crate) struct StreamingStep {
    pub(crate) id: String,
    pub(crate) provider_id: String,
    pub(crate) model: String,
    pub(crate) created_at: i64,
    blocks: Vec<StreamingBlock>,
}

/// One block of a [`StreamingStep`]. Calls the model is still writing are not streamed, so the
/// indexes can skip numbers.
#[derive(Debug)]
pub(crate) struct StreamingBlock {
    pub(crate) index: i32,
    pub(crate) content: ContentBlock,
    /// Whether the block is a web search that has not finished.
    pub(crate) searching: bool,
}

impl StreamingStep {
    pub(crate) fn new(step: StepStart, created_at: i64) -> Self {
        Self {
            id: step.message_id,
            provider_id: step.provider_id,
            model: step.model,
            created_at,
            blocks: Vec::new(),
        }
    }

    /// Blocks in ascending index order.
    pub(crate) fn blocks(&self) -> &[StreamingBlock] {
        &self.blocks
    }

    pub(crate) fn append_text(&mut self, delta: BlockDelta, at: i64) {
        self.finish_thinking(at, None);
        if let Some(ContentBlock::Text(text)) = self.content_mut(delta.block_index) {
            text.push_str(&delta.content);
            return;
        }
        self.put(delta.block_index, ContentBlock::Text(delta.content), false);
    }

    /// Appends thinking; `true` when the timeline may look different, which more text after the
    /// first line cannot cause.
    pub(crate) fn append_thinking(&mut self, delta: BlockDelta, at: i64) -> bool {
        let finished_other = self.finish_thinking(at, Some(delta.block_index));
        if let Some(ContentBlock::Thinking(block)) = self.content_mut(delta.block_index) {
            let first_line_ended = block.thinking.trim_start().contains('\n');
            block.thinking.push_str(&delta.content);
            return finished_other || !first_line_ended;
        }
        let block = ThinkingBlock {
            thinking: delta.content,
            started_at: Some(at),
            finished_at: None,
        };
        self.put(delta.block_index, ContentBlock::Thinking(block), false);
        true
    }

    pub(crate) fn start_search(&mut self, search: WebSearchStart, at: i64) {
        self.finish_thinking(at, None);
        if let Some((known, searching)) = self.search_mut(&search.id) {
            if !search.query.is_empty() {
                known.query = search.query;
            }
            *searching = true;
            return;
        }
        let block = WebSearchBlock {
            id: search.id,
            query: search.query,
            sources: Vec::new(),
        };
        self.put(search.block_index, ContentBlock::WebSearch(block), true);
    }

    pub(crate) fn finish_search(&mut self, search: WebSearchBlock, at: i64) {
        self.finish_thinking(at, None);
        if let Some((known, searching)) = self.search_mut(&search.id) {
            if !search.query.is_empty() {
                known.query = search.query;
            }
            known.sources = search.sources;
            *searching = false;
            return;
        }
        let next = self.blocks.last().map_or(0, |last| last.index + 1);
        self.put(next, ContentBlock::WebSearch(search), false);
    }

    /// Ends the open thinking at `at`, except the block at `keep`; `true` when any ended.
    fn finish_thinking(&mut self, at: i64, keep: Option<i32>) -> bool {
        let mut finished = false;
        for block in &mut self.blocks {
            if let ContentBlock::Thinking(thinking) = &mut block.content
                && thinking.finished_at.is_none()
                && keep != Some(block.index)
            {
                thinking.finished_at = Some(at);
                finished = true;
            }
        }
        finished
    }

    fn content_mut(&mut self, index: i32) -> Option<&mut ContentBlock> {
        self.blocks
            .iter_mut()
            .find(|block| block.index == index)
            .map(|block| &mut block.content)
    }

    fn search_mut(&mut self, id: &str) -> Option<(&mut WebSearchBlock, &mut bool)> {
        self.blocks
            .iter_mut()
            .find_map(|block| match &mut block.content {
                ContentBlock::WebSearch(search) if search.id == id => {
                    Some((search, &mut block.searching))
                }
                _ => None,
            })
    }

    fn put(&mut self, index: i32, content: ContentBlock, searching: bool) {
        let block = StreamingBlock {
            index,
            content,
            searching,
        };
        let position = self.blocks.partition_point(|known| known.index < index);
        match self.blocks.get_mut(position) {
            Some(known) if known.index == index => *known = block,
            _ => self.blocks.insert(position, block),
        }
    }
}
