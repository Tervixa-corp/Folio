//! Bounded conversion from the shared Word model to WordCraft's app model.
//!
//! The model crates intentionally have independent Rust types. Convert document stories a
//! paragraph at a time, recursively through tables, so a large document never needs a second
//! serialized copy of its complete body in memory. Embedded media and opaque streams are moved
//! directly because both models use the same `Arc<Vec<u8>>` representation.

use std::sync::Arc;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::DocbinError;

fn convert<T, U>(value: T) -> Result<U, DocbinError>
where
    T: Serialize,
    U: DeserializeOwned,
{
    let bytes = serde_json::to_vec(&value).map_err(|error| DocbinError::Malformed(format!("shared model conversion: {error}")))?;
    drop(value);
    serde_json::from_slice(&bytes).map_err(|error| DocbinError::Malformed(format!("shared model conversion: {error}")))
}

fn convert_ref<T, U>(value: &T) -> Result<U, DocbinError>
where
    T: Serialize,
    U: DeserializeOwned,
{
    let bytes = serde_json::to_vec(value).map_err(|error| DocbinError::Malformed(format!("shared model conversion: {error}")))?;
    serde_json::from_slice(&bytes).map_err(|error| DocbinError::Malformed(format!("shared model conversion: {error}")))
}

fn blocks(source: craft_wordmodel::Blocks) -> Result<wordcraft_doc::Blocks, DocbinError> {
    source
        .into_iter()
        .map(|block| {
            let block = Arc::try_unwrap(block).unwrap_or_else(|shared| (*shared).clone());
            block_value(block).map(Arc::new)
        })
        .collect()
}

fn block_value(source: craft_wordmodel::Block) -> Result<wordcraft_doc::Block, DocbinError> {
    match source {
        craft_wordmodel::Block::Para(paragraph) => paragraph_value(paragraph).map(wordcraft_doc::Block::Para),
        craft_wordmodel::Block::Table(table) => table_value(table).map(wordcraft_doc::Block::Table),
    }
}

fn paragraph_value(source: craft_wordmodel::para::Paragraph) -> Result<wordcraft_doc::para::Paragraph, DocbinError> {
    let craft_wordmodel::para::Paragraph { text, runs, props, mark, objects, section, .. } = source;
    let mut paragraph = wordcraft_doc::para::Paragraph::new();
    paragraph.text = text;
    paragraph.runs =
        runs.into_iter().map(|run| Ok(wordcraft_doc::para::Run { len: run.len, props: convert(run.props)? })).collect::<Result<_, DocbinError>>()?;
    paragraph.props = convert(props)?;
    paragraph.mark = convert(mark)?;
    paragraph.objects = objects.into_iter().map(object_value).collect::<Result<_, _>>()?;
    paragraph.section = section.map(|section| convert(*section).map(Box::new)).transpose()?;
    Ok(paragraph)
}

fn object_value(source: craft_wordmodel::para::InlineObject) -> Result<wordcraft_doc::para::InlineObject, DocbinError> {
    use craft_wordmodel::para::InlineObject as Source;
    use wordcraft_doc::para::InlineObject as Target;

    match source {
        Source::Group { w, h, float, ch_w, ch_h, children, canvas } => Ok(Target::Group {
            w,
            h,
            float: convert(float)?,
            ch_w,
            ch_h,
            children: children.into_iter().map(group_child_value).collect::<Result<_, _>>()?,
            canvas: canvas.map(convert).transpose()?,
        }),
        other => convert(other),
    }
}

fn group_child_value(source: craft_wordmodel::para::GroupChild) -> Result<wordcraft_doc::para::GroupChild, DocbinError> {
    Ok(wordcraft_doc::para::GroupChild { x: source.x, y: source.y, obj: object_value(source.obj)? })
}

fn table_value(source: craft_wordmodel::table::Table) -> Result<wordcraft_doc::table::Table, DocbinError> {
    Ok(wordcraft_doc::table::Table {
        props: convert(source.props)?,
        grid: source.grid,
        rows: source.rows.into_iter().map(row_value).collect::<Result<_, _>>()?,
        controls: convert(source.controls)?,
    })
}

fn row_value(source: craft_wordmodel::table::Row) -> Result<wordcraft_doc::table::Row, DocbinError> {
    Ok(wordcraft_doc::table::Row {
        props: convert(source.props)?,
        cells: source.cells.into_iter().map(cell_value).collect::<Result<_, _>>()?,
        controls: convert(source.controls)?,
    })
}

fn cell_value(source: craft_wordmodel::table::Cell) -> Result<wordcraft_doc::table::Cell, DocbinError> {
    Ok(wordcraft_doc::table::Cell { props: convert(source.props)?, blocks: blocks(source.blocks)?, controls: convert(source.controls)? })
}

fn part_value(source: craft_wordmodel::Part) -> Result<wordcraft_doc::Part, DocbinError> {
    Ok(wordcraft_doc::Part { kind: convert(source.kind)?, blocks: blocks(source.blocks)?, body: convert(source.body)? })
}

fn glossary_value(source: craft_wordmodel::BuildingBlock) -> Result<wordcraft_doc::BuildingBlock, DocbinError> {
    Ok(wordcraft_doc::BuildingBlock {
        name: source.name,
        gallery: source.gallery,
        category: source.category,
        description: source.description,
        guid: source.guid,
        style: source.style,
        types: source.types,
        behaviors: source.behaviors,
        blocks: blocks(source.blocks)?,
    })
}

/// Converts the shared reader's model without copying the full document or its embedded media.
///
/// The DOC reader leaves WordCraft-only transient fit state, editor fragments, and style change
/// annotations at their defaults; the persistent document fields are transferred here. Body and
/// table-cell stories are mapped one paragraph at a time, while shared media buffers are moved.
pub fn from_shared_model(source: craft_wordmodel::Document) -> Result<wordcraft_doc::Document, DocbinError> {
    let craft_wordmodel::Document {
        body,
        last_section,
        parts,
        styles,
        numbering,
        comments,
        revisions,
        settings,
        core,
        sources,
        custom_props,
        footnote_separators,
        endnote_separators,
        media,
        passthrough,
        glossary,
        ..
    } = source;

    let mut document = wordcraft_doc::Document::new();
    document.body = blocks(body)?;
    document.last_section = convert(last_section)?;
    document.parts = parts.into_iter().map(|(id, part)| Ok((id, part_value(part)?))).collect::<Result<_, DocbinError>>()?;
    document.styles = Arc::new(convert((*styles).clone())?);
    document.numbering = Arc::new(convert((*numbering).clone())?);
    document.comments = convert(comments)?;
    document.revisions = convert(revisions)?;
    document.settings = convert(settings)?;
    document.core = convert(core)?;
    document.sources = convert(sources)?;
    document.custom_props = convert(custom_props)?;
    document.footnote_separators = convert(footnote_separators)?;
    document.endnote_separators = convert(endnote_separators)?;
    document.media = media;
    document.passthrough = passthrough;
    document.glossary = glossary.into_iter().map(glossary_value).collect::<Result<_, _>>()?;
    Ok(document)
}

fn to_blocks(source: &wordcraft_doc::Blocks) -> Result<craft_wordmodel::Blocks, DocbinError> {
    source.iter().map(|block| to_block_value(block).map(Arc::new)).collect()
}

fn to_block_value(source: &wordcraft_doc::Block) -> Result<craft_wordmodel::Block, DocbinError> {
    match source {
        wordcraft_doc::Block::Para(paragraph) => to_paragraph_value(paragraph).map(craft_wordmodel::Block::Para),
        wordcraft_doc::Block::Table(table) => to_table_value(table).map(craft_wordmodel::Block::Table),
    }
}

fn to_paragraph_value(source: &wordcraft_doc::para::Paragraph) -> Result<craft_wordmodel::para::Paragraph, DocbinError> {
    let mut paragraph = craft_wordmodel::para::Paragraph::new();
    paragraph.text = source.text.clone();
    paragraph.runs = source
        .runs
        .iter()
        .map(|run| Ok(craft_wordmodel::para::Run { len: run.len, props: convert_ref(&run.props)? }))
        .collect::<Result<_, DocbinError>>()?;
    paragraph.props = convert_ref(&source.props)?;
    paragraph.mark = convert_ref(&source.mark)?;
    paragraph.objects = source.objects.iter().map(to_object_value).collect::<Result<_, _>>()?;
    paragraph.section = source.section.as_deref().map(|section| convert_ref(section).map(Box::new)).transpose()?;
    Ok(paragraph)
}

fn to_object_value(source: &wordcraft_doc::para::InlineObject) -> Result<craft_wordmodel::para::InlineObject, DocbinError> {
    use craft_wordmodel::para::InlineObject as Target;
    use wordcraft_doc::para::InlineObject as Source;

    match source {
        Source::Group { w, h, float, ch_w, ch_h, children, canvas } => Ok(Target::Group {
            w: *w,
            h: *h,
            float: convert_ref(float)?,
            ch_w: *ch_w,
            ch_h: *ch_h,
            children: children.iter().map(to_group_child_value).collect::<Result<_, _>>()?,
            canvas: canvas.as_ref().map(convert_ref).transpose()?,
        }),
        other => convert_ref(other),
    }
}

fn to_group_child_value(source: &wordcraft_doc::para::GroupChild) -> Result<craft_wordmodel::para::GroupChild, DocbinError> {
    Ok(craft_wordmodel::para::GroupChild { x: source.x, y: source.y, obj: to_object_value(&source.obj)? })
}

fn to_table_value(source: &wordcraft_doc::table::Table) -> Result<craft_wordmodel::table::Table, DocbinError> {
    Ok(craft_wordmodel::table::Table {
        props: convert_ref(&source.props)?,
        grid: source.grid.clone(),
        rows: source.rows.iter().map(to_row_value).collect::<Result<_, _>>()?,
        controls: convert_ref(&source.controls)?,
    })
}

fn to_row_value(source: &wordcraft_doc::table::Row) -> Result<craft_wordmodel::table::Row, DocbinError> {
    Ok(craft_wordmodel::table::Row {
        props: convert_ref(&source.props)?,
        cells: source.cells.iter().map(to_cell_value).collect::<Result<_, _>>()?,
        controls: convert_ref(&source.controls)?,
    })
}

fn to_cell_value(source: &wordcraft_doc::table::Cell) -> Result<craft_wordmodel::table::Cell, DocbinError> {
    Ok(craft_wordmodel::table::Cell {
        props: convert_ref(&source.props)?,
        blocks: to_blocks(&source.blocks)?,
        controls: convert_ref(&source.controls)?,
    })
}

fn to_part_value(source: &wordcraft_doc::Part) -> Result<craft_wordmodel::Part, DocbinError> {
    Ok(craft_wordmodel::Part { kind: convert_ref(&source.kind)?, blocks: to_blocks(&source.blocks)?, body: convert_ref(&source.body)? })
}

fn to_glossary_value(source: &wordcraft_doc::BuildingBlock) -> Result<craft_wordmodel::BuildingBlock, DocbinError> {
    Ok(craft_wordmodel::BuildingBlock {
        name: source.name.clone(),
        gallery: source.gallery.clone(),
        category: source.category.clone(),
        description: source.description.clone(),
        guid: source.guid.clone(),
        style: source.style.clone(),
        types: source.types.clone(),
        behaviors: source.behaviors.clone(),
        blocks: to_blocks(&source.blocks)?,
    })
}

/// Converts a Folio/WordCraft document into the shared Word model for binary `.doc` writing,
/// sharing `Arc<Vec<u8>>` media buffers without copying their bytes.
pub fn to_shared_model(source: &wordcraft_doc::Document) -> Result<craft_wordmodel::Document, DocbinError> {
    let mut document = craft_wordmodel::Document::new();
    document.body = to_blocks(&source.body)?;
    document.last_section = convert_ref(&source.last_section)?;
    document.parts = source.parts.iter().map(|(&id, part)| Ok((id, to_part_value(part)?))).collect::<Result<_, DocbinError>>()?;
    document.styles = Arc::new(convert_ref(source.styles.as_ref())?);
    document.numbering = Arc::new(convert_ref(source.numbering.as_ref())?);
    document.comments = convert_ref(&source.comments)?;
    document.revisions = convert_ref(&source.revisions)?;
    document.settings = convert_ref(&source.settings)?;
    document.core = convert_ref(&source.core)?;
    document.sources = convert_ref(&source.sources)?;
    document.custom_props = convert_ref(&source.custom_props)?;
    document.footnote_separators = convert_ref(&source.footnote_separators)?;
    document.endnote_separators = convert_ref(&source.endnote_separators)?;
    document.media = source.media.clone();
    document.passthrough = source.passthrough.clone();
    document.glossary = source.glossary.iter().map(to_glossary_value).collect::<Result<_, _>>()?;
    Ok(document)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bridges_nested_stories_and_moves_media_without_copying() {
        let mut source = craft_wordmodel::Document::new();
        let long_text = "x".repeat(4 << 20);
        let mut body_para = craft_wordmodel::para::Paragraph::with_text(&long_text, Default::default());
        body_para.objects.push(craft_wordmodel::para::InlineObject::Group {
            w: 32.0,
            h: 24.0,
            float: Default::default(),
            ch_w: 64.0,
            ch_h: 48.0,
            children: vec![craft_wordmodel::para::GroupChild {
                x: 4.0,
                y: 6.0,
                obj: craft_wordmodel::para::InlineObject::Field {
                    instr: "PAGE".into(),
                    result: "7".into(),
                    locked: true,
                    dirty: false,
                    code: false,
                    form: String::new(),
                },
            }],
            canvas: None,
        });
        let cell = craft_wordmodel::table::Cell::with_text("nested cell");
        let table = craft_wordmodel::table::Table {
            rows: vec![craft_wordmodel::table::Row { cells: vec![cell], ..Default::default() }],
            ..Default::default()
        };
        source.body = vec![Arc::new(craft_wordmodel::Block::Para(body_para)), Arc::new(craft_wordmodel::Block::Table(table))];
        source.parts.insert(
            12,
            craft_wordmodel::Part {
                kind: craft_wordmodel::PartKind::TextBox,
                blocks: vec![craft_wordmodel::para_block(craft_wordmodel::para::Paragraph::with_text("part story", Default::default()))],
                ..Default::default()
            },
        );
        source.settings.compat_mode = 11;
        let image = Arc::new(vec![0x5a; 1 << 20]);
        source.media.insert("image1.png".into(), image.clone());

        let document = from_shared_model(source).expect("model conversion");
        assert_eq!(document.body.len(), 2);
        assert_eq!(document.body[0].as_para().map(|p| p.text.as_str()), Some(long_text.as_str()));
        let group = match &document.body[0].as_para().expect("paragraph").objects[0] {
            wordcraft_doc::para::InlineObject::Group { children, ch_w, .. } => {
                assert_eq!(*ch_w, 64.0);
                children
            }
            other => panic!("expected grouped object, got {other:?}"),
        };
        assert_eq!((group[0].x, group[0].y), (4.0, 6.0));
        assert!(
            matches!(&group[0].obj, wordcraft_doc::para::InlineObject::Field { instr, result, locked: true, .. } if instr == "PAGE" && result == "7")
        );
        let table = document.body[1].as_table().expect("table block");
        assert_eq!(table.rows[0].cells[0].blocks[0].as_para().map(|p| p.text.as_str()), Some("nested cell"));
        assert_eq!(document.parts[&12].blocks[0].as_para().map(|p| p.text.as_str()), Some("part story"));
        assert_eq!(document.settings.compat_mode, 11);
        assert!(Arc::ptr_eq(document.media.get("image1.png").expect("moved media"), &image));
        assert!(document.fit_state.is_none());
    }
}
