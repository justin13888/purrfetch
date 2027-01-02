//! Walking table b-trees and reading their pages.

use std::os::unix::fs::FileExt as _;

use super::{Database, Error, HEADER_LEN, Result, record::varint};

const PAGE_LEAF_TABLE: u8 = 0x0D;

const PAGE_INTERIOR_TABLE: u8 = 0x05;

pub(super) enum Node<'p> {
    LeafHeader(u16),
    Leaf(&'p [u8]),
    Interior,
}

pub(super) struct LocalPayload<'p> {
    pub(super) bytes: &'p [u8],
    total_len: u64,
    overflow: Option<u32>,
}

impl Database {
    fn read_page(&self, page_no: u32) -> Result<Vec<u8>> {
        let mut page = vec![0u8; self.page_size as usize];
        self.file
            .read_exact_at(&mut page, self.page_offset(page_no)?)?;
        Ok(page)
    }

    fn page_offset(&self, page_no: u32) -> Result<u64> {
        if page_no == 0 || page_no > self.page_count {
            return Err(Error::Corrupt("page number out of range"));
        }
        Ok(u64::from(page_no - 1) * u64::from(self.page_size))
    }

    /// Visit every leaf page of the table b-tree rooted at `root`, read in
    /// full.
    pub(super) fn walk_leaves(
        &self,
        root: u32,
        mut visit: impl FnMut(&[u8], u32) -> Result<()>,
    ) -> Result<()> {
        self.walk(root, true, |page_no, node| match node {
            Node::Leaf(page) => visit(page, page_no),
            _ => Ok(()),
        })
    }

    /// Depth-first walk of the table b-tree rooted at `root`. Leaf pages are
    /// passed whole when `full_leaves`, otherwise only their cell count.
    /// Every page is visited at most once, so a corrupt pointer cycle ends
    /// the walk with an error instead of looping.
    pub(super) fn walk(
        &self,
        root: u32,
        full_leaves: bool,
        mut visit: impl FnMut(u32, Node<'_>) -> Result<()>,
    ) -> Result<()> {
        let mut seen = std::collections::HashSet::new();
        let mut stack = vec![root];
        while let Some(page_no) = stack.pop() {
            if !seen.insert(page_no) {
                return Err(Error::Corrupt("b-tree page reached twice"));
            }
            let header_at = if page_no == 1 { HEADER_LEN } else { 0 };
            let offset = self.page_offset(page_no)?;
            let mut head = [0u8; 12];
            self.file
                .read_exact_at(&mut head, offset + header_at as u64)?;
            match head[0] {
                PAGE_LEAF_TABLE if !full_leaves => {
                    visit(page_no, Node::LeafHeader(be_u16(&head[3..5])))?;
                }
                PAGE_LEAF_TABLE => {
                    let page = self.read_page(page_no)?;
                    visit(page_no, Node::Leaf(&page))?;
                }
                PAGE_INTERIOR_TABLE => {
                    let page = self.read_page(page_no)?;
                    let cells = usize::from(be_u16(&head[3..5]));
                    let pointers = header_at + 12;
                    for i in 0..cells {
                        let cell = cell_offset(&page, pointers, i)?;
                        let child = page
                            .get(cell..cell + 4)
                            .ok_or(Error::Corrupt("interior cell out of bounds"))?;
                        stack.push(be_u32(child));
                    }
                    stack.push(be_u32(&head[8..12]));
                    visit(page_no, Node::Interior)?;
                }
                0x02 | 0x0A => return Err(Error::Unsupported("table is not a rowid table")),
                _ => return Err(Error::Corrupt("unknown b-tree page type")),
            }
        }
        Ok(())
    }

    /// The byte offset of each cell on a table leaf page.
    pub(super) fn leaf_cells(&self, page: &[u8], page_no: u32) -> Result<Vec<usize>> {
        let header_at = if page_no == 1 { HEADER_LEN } else { 0 };
        let cells = usize::from(be_u16(
            page.get(header_at + 3..header_at + 5)
                .ok_or(Error::Corrupt("short page"))?,
        ));
        (0..cells)
            .map(|i| cell_offset(page, header_at + 8, i))
            .collect()
    }

    /// The part of a leaf cell's payload stored on the page itself.
    pub(super) fn local_payload<'p>(
        &self,
        page: &'p [u8],
        cell: usize,
    ) -> Result<LocalPayload<'p>> {
        let (payload_len, a) = varint(page.get(cell..).unwrap_or_default())?;
        let (_rowid, b) = varint(page.get(cell + a..).unwrap_or_default())?;
        let start = cell + a + b;
        let usable = u64::from(self.usable_size);
        let max_local = usable - 35;
        let local_len = if payload_len <= max_local {
            payload_len
        } else {
            let min_local = (usable - 12) * 32 / 255 - 23;
            let k = min_local + (payload_len - min_local) % (usable - 4);
            if k <= max_local { k } else { min_local }
        };
        let end = start + local_len as usize;
        let bytes = page
            .get(start..end)
            .ok_or(Error::Corrupt("cell payload out of bounds"))?;
        let overflow = if local_len < payload_len {
            let pointer = page
                .get(end..end + 4)
                .ok_or(Error::Corrupt("overflow pointer out of bounds"))?;
            Some(be_u32(pointer))
        } else {
            None
        };
        Ok(LocalPayload {
            bytes,
            total_len: payload_len,
            overflow,
        })
    }

    /// A leaf cell's whole payload, following its overflow chain.
    pub(super) fn full_payload(&self, page: &[u8], cell: usize, limit: u64) -> Result<Vec<u8>> {
        let local = self.local_payload(page, cell)?;
        if local.total_len > limit {
            return Err(Error::Corrupt("payload larger than expected"));
        }
        let total = local.total_len as usize;
        let mut payload = Vec::with_capacity(total);
        payload.extend_from_slice(local.bytes);
        let mut next = local.overflow;
        let mut seen = std::collections::HashSet::new();
        while payload.len() < total {
            let page_no = next.ok_or(Error::Corrupt("overflow chain ends early"))?;
            if !seen.insert(page_no) {
                return Err(Error::Corrupt("overflow chain loops"));
            }
            let page = self.read_page(page_no)?;
            let content = &page[4..self.usable_size as usize];
            let take = content.len().min(total - payload.len());
            payload.extend_from_slice(&content[..take]);
            next = Some(be_u32(&page[..4])).filter(|&n| n != 0);
        }
        Ok(payload)
    }
}

/// The offset of cell `i`, from the cell pointer array at `pointers`.
fn cell_offset(page: &[u8], pointers: usize, i: usize) -> Result<usize> {
    let at = pointers + 2 * i;
    let pointer = page
        .get(at..at + 2)
        .ok_or(Error::Corrupt("cell pointer out of bounds"))?;
    let offset = usize::from(be_u16(pointer));
    if offset >= page.len() {
        return Err(Error::Corrupt("cell out of bounds"));
    }
    Ok(offset)
}

fn be_u16(bytes: &[u8]) -> u16 {
    u16::from_be_bytes([bytes[0], bytes[1]])
}

pub(super) fn be_u32(bytes: &[u8]) -> u32 {
    u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}
