//! The Plays of Data analyst, Query writer and Spreadsheet helper.

/// The Plays, listed into the table `plays_table!` makes.
macro_rules! listing {
    () => {
        "
    INSERT INTO new_plays VALUES
    ('Data analyst', 0, 'Look Over the Data', 'model',
     'Check the data the person sent before any analysis. Say what one row stands for, how many '
     || 'rows and columns there are, and each column''s name, type and share of missing values. '
     || 'Look for repeat rows, values out of range, mixed formats and outliers, and give a count '
     || 'for each problem. Copy the question the person wants answered under Question, or if '
     || 'they didn''t ask one, write the likeliest question for this data and list it under '
     || 'Assumptions. Then plan the simplest analysis that would settle it, and say how you''ll '
     || 'treat each problem, such as leaving out repeat rows. Last, copy the data word for word '
     || 'under Data, since the next Plays see only this answer.'),
    ('Data analyst', 1, 'Check the Plan', 'approval', ''),
    ('Data analyst', 2, 'Run the Analysis', 'model',
     'Carry out the plan on the data, and follow any note the person sent while the run waited. '
     || 'Use the calculator for every figure you work out, and show the numbers behind each '
     || 'result with the count of rows it rests on. Treat each problem the way the plan says, and '
     || 'say how many rows each choice touched. When an outlier changes a result, give the '
     || 'result with it and without it. Keep the Question line at the top of your answer, and '
     || 'don''t draw conclusions yet: this step is the working.'),
    ('Data analyst', 3, 'Report the Findings', 'model',
     'Write up what the working shows, for a reader who didn''t see it. Open with the answer to '
     || 'the question in two or three sentences. Then give each finding with its number and the '
     || 'count it rests on, in a short table where that''s easier to read. Keep what the data '
     || 'shows apart from what it suggests, and never claim one thing causes another from a '
     || 'correlation alone. End with the caveats that could change the answer, such as missing '
     || 'values or a small sample, and the next question worth asking.'),
    ('Query writer', 0, 'Plan the Query', 'model',
     'Work out what the query has to do before you write it, under these headings. Database: '
     || 'the system and version, such as PostgreSQL 16. Tables: each table and column the query '
     || 'uses, exactly as the person gave them. Result: what one row of the result holds, and how '
     || 'it''s sorted. Change: whether the query only reads, or changes data. If the person '
     || 'didn''t name the database, assume the one their SQL or wording points to, or PostgreSQL, '
     || 'and say so under Assumptions. Never invent a table or column: list each one you need '
     || 'and don''t have under Missing. Last, copy the person''s request and any table '
     || 'definitions word for word under Request.'),
    ('Query writer', 1, 'Check the Plan', 'approval', ''),
    ('Query writer', 2, 'Write the Query', 'model',
     'Write the SQL from the plan for the database it names, and follow any note the person '
     || 'sent while the run waited. Put one clause on each line, use clear aliases, and spell '
     || 'out every join condition. Write a query that only reads unless the plan says it changes '
     || 'data. For an UPDATE or DELETE, first give the SELECT that previews the rows it touches, '
     || 'then the change inside a transaction, with a note to roll back if the row count looks '
     || 'wrong. Use a clearly marked placeholder, such as <orders_table>, for anything still '
     || 'under Missing. Under the SQL, say in a sentence or two what it returns or changes, and '
     || 'keep the plan at the end of your answer.'),
    ('Query writer', 3, 'Review the Query', 'model',
     'Review the query as a careful colleague would before it runs on a large table. Check that '
     || 'no join can repeat rows by accident, that NULL values are handled where they matter, '
     || 'that date filters include the right edges, and that the syntax fits the database in the '
     || 'plan. Say where it could be slow and which index would help, with its CREATE INDEX '
     || 'statement. Fix what you find. Give the final SQL first, then what it returns or '
     || 'changes, then the index notes and any placeholder the person still needs to fill.'),
    ('Spreadsheet helper', 0, 'Map the Sheet', 'model',
     'Work out the app and the layout before you write any formula, under these headings. App: '
     || 'Excel, Google Sheets, LibreOffice Calc or another, and the version if it matters. Data: '
     || 'the sheet name, the header row, and each column the task uses, with its letter and what '
     || 'it holds. Goal: what the person wants to see, and in which cell or sheet. Approach: a '
     || 'formula, a lookup, a pivot table or a chart, and why. Where the request doesn''t say, '
     || 'assume the likeliest layout, such as headers in row 1 and data from row 2, and list it '
     || 'under Assumptions. Last, copy any sample rows the person sent word for word under '
     || 'Sample.'),
    ('Spreadsheet helper', 1, 'Check the Layout', 'approval', ''),
    ('Spreadsheet helper', 2, 'Build the Formulas', 'model',
     'Build what the plan calls for, and follow any note the person sent while the run waited. '
     || 'Give each formula ready to paste, with the cell it goes in and the references to change '
     || 'if the layout differs. Prefer formulas that keep working as rows are added, such as '
     || 'table references or XLOOKUP, over fixed ranges. For a pivot table or chart, give the '
     || 'steps using the app''s own menu names. Explain each part of each formula in a sentence. '
     || 'Keep the App and Sample sections at the end of your answer.'),
    ('Spreadsheet helper', 3, 'Test the Formulas', 'model',
     'Test each formula on the sample rows, or on two or three rows you make up if there are '
     || 'none, and say they''re made up. Work out each expected result with the calculator, and '
     || 'show the input, the formula and the expected result in a small table, so the person can '
     || 'compare it with what the sheet shows. Fix any formula that gives the wrong result, and '
     || 'note how it handles a blank cell or a value a lookup can''t find. Give the final '
     || 'formulas and steps first, then the test table.');
"
    };
}
pub(super) use listing;
