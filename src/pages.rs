//! What the page with the settings shows.

use crate::panel::{Field, Page, Section};

pub(crate) const PAGE: Page = Page {
    title: "Trim",
    help: "What a trim keeps, and how long it can be undone.",
    sections: &[
        Section {
            id: "kept",
            title: "What is kept",
            fields: &[
                Field {
                    unit: "seconds",
                    mark: "careful",
                    ..Field::new("max-inhabited-seconds", "Chunks are kept above")
                },
                Field {
                    unit: "chunks",
                    mark: "careful",
                    ..Field::new("protect-radius", "Around homes, portals and deaths")
                },
                Field {
                    unit: "chunks",
                    mark: "careful",
                    ..Field::new("spawn-radius", "Around the world spawn")
                },
            ],
        },
        Section {
            id: "back",
            title: "Getting chunks back",
            fields: &[
                Field {
                    unit: "days",
                    mark: "careful",
                    ..Field::new("keep-days", "A trim can be undone for")
                },
                Field {
                    mark: "careful",
                    ..Field::new("backup-first", "Backup before the first trim")
                },
            ],
        },
        Section {
            id: "chat",
            title: "Messages in the chat",
            fields: &[
                Field::new("chat.name", "Name in front"),
                Field::new("chat.accent", "Colour of the name"),
                Field::new("chat.marks", "Colour of the marks"),
                Field::new("chat.text", "Colour of the text"),
                Field::new("chat.values", "Colour of the values"),
                Field::new("chat.errors", "Colour of mistakes"),
            ],
        },
    ],
};
