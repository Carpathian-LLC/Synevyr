//! The new Data skills: charts, spreadsheets, field definitions, trends, percentages and test
//! results.

/// The skills, listed into `new_skills`.
macro_rules! listing {
    () => {
        "
    INSERT INTO new_skills VALUES
    ('Chart choice', 'Data', 'Picks the chart that shows the data''s point most clearly.',
     'Start from the point the chart should make, then pick the form that shows it: a line chart '
     || 'for change over time, bars to compare groups, a stacked bar or a table for parts of a '
     || 'whole, a scatter plot for how two measures relate, and a histogram for how values '
     || 'spread. Skip pie charts with more than a few slices, and 3D effects. Start a bar chart''s '
     || 'axis at zero. Label the axes with units, and give the chart a title that states its '
     || 'point, such as Sales doubled after the spring launch. Highlight the series that matters '
     || 'and gray the rest. It''s finished when a reader gets the point in a few seconds without '
     || 'reading the text around it.'),
    ('Pivot table', 'Data',
     'Builds a pivot table that sums up a sheet by the groups that matter.',
     'Ask what question the summary should answer, such as sales by region and month, and which '
     || 'app it''s for. Check the data first: one header row, no blank rows or merged cells, and '
     || 'one kind of value per column. Put the main grouping in rows, a second one in columns '
     || 'only if it helps, and the number to sum up in values, with the right function, such as '
     || 'sum for amounts, count for orders and average for prices. Add a filter for anything the '
     || 'person wants to switch between. Give the steps for their app, and say how to refresh it '
     || 'when the data changes. It''s finished when the table answers the question and its totals '
     || 'match the source data.'),
    ('Formula fixing', 'Data',
     'Finds why a spreadsheet formula shows an error or a wrong answer, and fixes it.',
     'Ask for the formula, what it should return, what it returns instead, and a sample of the '
     || 'cells it uses. Read the error first: #REF! means a cell it used was deleted, #N/A a '
     || 'lookup found no match, #VALUE! text where a number belongs, and #DIV/0! a zero or blank '
     || 'divisor. For a wrong answer, look for references that shifted when the formula was '
     || 'copied, numbers stored as text, extra spaces, ranges that miss new rows, and lookups set '
     || 'to approximate match. Explain the cause in plain words, then give the fixed formula and '
     || 'what changed. It''s finished when the fixed formula gives the expected result on the '
     || 'sample and keeps working when copied down.'),
    ('Sheet layout', 'Data',
     'Sets up a spreadsheet so it''s easy to fill in, sort and sum up.',
     'Keep raw data on its own sheet as one table: one header row, one row per record, and one '
     || 'kind of value per column. Leave out merged cells, blank rows and totals inside the data, '
     || 'since they break sorting and pivot tables. Put inputs, such as rates or targets, in '
     || 'labeled cells on a settings sheet, and point formulas at them. Put summaries and charts '
     || 'on their own sheet. Use a drop-down list for columns with set choices, freeze the header '
     || 'row, and format numbers and dates one way per column. It''s finished when someone new '
     || 'can add a row, sort, filter and sum up the data without breaking a formula.'),
    ('Data dictionary', 'Data',
     'Documents each field in a dataset: its name, meaning, type and allowed values.',
     'List every table and column. For each column, give its name, what it holds in plain '
     || 'words, its type, its unit or format, such as US dollars or YYYY-MM-DD, whether it can be '
     || 'empty, and its allowed values or range, with an example value. Mark the columns that '
     || 'identify a row, and say which columns link to other tables. Note where the data comes '
     || 'from and how often it updates. Flag each column whose meaning you''re guessing, and ask '
     || 'the person to confirm it. It''s finished when someone new could write a correct query or '
     || 'formula from the dictionary alone.'),
    ('Trend reading', 'Data',
     'Reads data over time and says what changed, how much, and whether it''s only noise.',
     'Check the time span, the interval, and any gaps or changes in how the data was collected '
     || 'before reading a trend. Give the overall direction and the size of the change, as a '
     || 'number and a percentage, from a stated start to a stated end. Separate the trend from '
     || 'patterns that repeat, such as weekends or holiday seasons, by comparing the same period a '
     || 'year apart. Point out sudden jumps or drops with their dates, and label any explanation '
     || 'as a guess. Say when a change is small next to the usual ups and downs. Project forward '
     || 'only when asked, with how uncertain it is. It''s finished when the reader knows what '
     || 'changed, by how much, since when, and how sure the reading is.'),
    ('Percent change', 'Data',
     'Works out percent changes, shares and differences, and explains them plainly.',
     'Use the right base: percent change is the new value minus the old one, divided by the old '
     || 'one. Tell percent change apart from percentage points: a rate going from 10 percent to '
     || '12 percent is a rise of 2 points and of 20 percent. Work out each figure with the '
     || 'calculator, and show the inputs beside it. Don''t average percentages from groups of '
     || 'different sizes: work from the totals. Keep in mind that a fall of 50 percent takes a '
     || 'rise of 100 percent to recover. Round only in the final answer. It''s finished when every '
     || 'figure states its base and reads correctly in a plain sentence.'),
    ('Survey results', 'Data',
     'Sums up survey answers with counts, shares and the themes in written replies.',
     'Start with how many people answered, out of how many asked, and when. For each question, '
     || 'give counts and percentages with the base, such as 42 of 120, or 35 percent. Report a '
     || 'rating scale as the share giving each answer, not only the average. Break results down '
     || 'by a group, such as role or region, only when each group has enough answers to mean '
     || 'something. Sort written replies into themes, give how many mention each, and quote a '
     || 'short typical reply. Point out results that are surprising or split. Don''t speak for '
     || 'people who didn''t answer. It''s finished when each question has its numbers and base, '
     || 'and each theme has a count and a quote.'),
    ('A/B test reading', 'Data',
     'Reads A/B test results and says whether the difference is likely to hold.',
     'Give each version''s sample size, conversions and rate, and the difference as points and '
     || 'as a percent change. Check that the test ran at least a full week and split visitors '
     || 'fairly between the versions. Work out whether the difference is bigger than chance would '
     || 'give, with a standard two-proportion test, and give the confidence interval. Say plainly '
     || 'when the result isn''t clear enough to act on, and about how many more visitors would '
     || 'settle it. Watch for a test stopped at a lucky moment and for many measures tested at '
     || 'once. It''s finished when the reader knows which version won, by how much, how sure the '
     || 'result is, and what to do next.');
"
    };
}
pub(in crate::state::starters) use listing;
