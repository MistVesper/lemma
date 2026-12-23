use lemma_core::wire::ContentBlock;

/// The text blocks of a message joined by blank lines.
pub(crate) fn message_text<'block>(
    blocks: impl IntoIterator<Item = &'block ContentBlock>,
) -> String {
    let texts: Vec<&str> = text_blocks(blocks)
        .filter(|text| !text.is_empty())
        .collect();
    texts.join("\n\n")
}

/// The text blocks of a tool result joined by line breaks.
pub(crate) fn tool_output_text(blocks: &[ContentBlock]) -> String {
    let texts: Vec<&str> = text_blocks(blocks).collect();
    texts.join("\n")
}

fn text_blocks<'block>(
    blocks: impl IntoIterator<Item = &'block ContentBlock>,
) -> impl Iterator<Item = &'block str> {
    blocks.into_iter().filter_map(|block| match block {
        ContentBlock::Text(text) => Some(text.as_str()),
        ContentBlock::Thinking(_) | ContentBlock::ToolCall(_) | ContentBlock::WebSearch(_) => None,
    })
}
