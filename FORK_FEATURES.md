# What this DBDelve fork adds

With three queries in one tab, which one will **Ctrl+Enter** run? In this
fork, a blue outline shows you before you press a key. After a batch runs,
click the check mark beside any query to see its result.

[SQL editor](#sql-editor) · [Results grid](#results-grid) ·
[Tabs and connections](#tabs-and-connections) · [Also in upstream](#also-in-upstream)

This guide covers 14 additions to [upstream DBDelve at `2826458`](https://github.com/ShayanAbbas1/dbdelve/commit/2826458234800eebb5bde767b153a7553e58fb65).
I took the screenshots on Linux using a build of this fork based on DBDelve
0.8.2 and a sample SQLite database. On macOS, use **Cmd** in place of **Ctrl**
for the shortcuts below.

<details>
<summary>Try the examples with the same 12 orders</summary>

Open a new, empty SQLite database in **Read-write** mode. Run the two statements
below, then refresh the schema. Use a separate query tab for the examples.

```sql
CREATE TABLE orders (
    id INTEGER PRIMARY KEY,
    customer TEXT NOT NULL,
    city TEXT NOT NULL,
    category TEXT NOT NULL,
    amount INTEGER NOT NULL,
    status TEXT NOT NULL
);

INSERT INTO orders VALUES
    (1001, 'Avery',  'Boston',   'Books', 180, 'Paid'),
    (1002, 'Blake',  'Denver',   'Paper', 240, 'Pending'),
    (1003, 'Casey',  'Austin',   'Books', 320, 'Paid'),
    (1004, 'Drew',   'Boston',   'Paper', 120, 'Paid'),
    (1005, 'Ellis',  'Miami',    'Books', 270, 'Pending'),
    (1006, 'Finn',   'Portland', 'Books', 450, 'Paid'),
    (1007, 'Grace',  'Denver',   'Paper', 360, 'Paid'),
    (1008, 'Harper', 'Boston',   'Books', 150, 'Pending'),
    (1009, 'Iris',   'Miami',    'Paper', 280, 'Paid'),
    (1010, 'Jude',   'Denver',   'Books', 390, 'Paid'),
    (1011, 'Kelly',  'Portland', 'Paper', 210, 'Pending'),
    (1012, 'Logan',  'Boston',   'Books', 520, 'Paid');
```

</details>

## SQL editor

### 1. See which query will run

Put the cursor on `WHERE status = 'Paid'` and press **Ctrl+Enter**. The outline
covers lines 3–7. Only the middle query runs, returning one row per city.

![Three queries in one tab. A blue outline surrounds the middle query and a green check shows five rows.](.github/assets/fork/active-query.png)

<details>
<summary>Copy the SQL and compare the outline before and after moving the cursor</summary>

```sql
SELECT COUNT(*) AS total FROM orders;

SELECT city, COUNT(*) AS paid_orders, SUM(amount) AS revenue
FROM orders
WHERE status = 'Paid'
GROUP BY city
ORDER BY revenue DESC;

SELECT customer, amount FROM orders WHERE amount > 300;
```

The outline appears before you run anything.

![The cursor is on the WHERE clause. The middle query has an outline and no execution time yet.](.github/assets/fork/before-run.png)

Move the cursor to the blank line between queries. The outline disappears.
Pressing **Ctrl+Enter** there leaves the previous result and timing in place.

![The cursor is on line 8. The outline is gone and the five-row timing remains on line 7.](.github/assets/fork/between-queries.png)

</details>

### 2. Run a whole transaction or just one statement

On `BEGIN`, **Run** targets the whole block through `COMMIT` or `ROLLBACK`.

![The cursor on BEGIN frames both SELECT statements and the closing ROLLBACK.](.github/assets/fork/transaction-block.png)

Move the cursor to the first `SELECT` to run just that statement. In this
example, you get the five orders worth at least 300. The opening and closing
commands stay in the editor.

![Only the first SELECT inside the transaction is outlined. Its mark shows five rows.](.github/assets/fork/transaction-statement.png)

<details>
<summary>Try the transaction, a subquery, a CTE, UNION ALL and Explain</summary>

```sql
BEGIN;

SELECT customer, city, amount
FROM orders
WHERE amount >= 300;

SELECT SUM(amount) AS total
FROM orders;

ROLLBACK;
```

A cursor on the closing command runs just that command. If you put it inside
a nested query, **Run** picks the innermost query that contains it.

```sql
SELECT customer, city, amount
FROM orders
WHERE amount > (
    SELECT AVG(amount)
    FROM orders
    WHERE status = 'Paid'
)
ORDER BY amount DESC;
```

Place the cursor on `AVG` to check the average paid order amount, **327.5**.

![Only the nested SELECT AVG is outlined and it returns one row.](.github/assets/fork/subquery.png)

**Explain** uses the same range. The plan header shows the inner query.

![SQLite plan for SELECT AVG alone, with a scan of orders.](.github/assets/fork/explain-inner.png)

You can also run the body of a common table expression (CTE) to inspect the
eight paid orders before grouping them.

```sql
WITH paid AS (
    SELECT city, amount
    FROM orders
    WHERE status = 'Paid'
)
SELECT city, SUM(amount) AS revenue
FROM paid
GROUP BY city;
```

![The SELECT inside WITH paid AS is outlined and returns eight rows.](.github/assets/fork/cte.png)

A `UNION ALL` stays together. Both branches share the final `ORDER BY`.

```sql
SELECT customer, amount
FROM orders WHERE city = 'Boston'
UNION ALL
SELECT customer, amount
FROM orders WHERE city = 'Miami'
ORDER BY amount DESC;
```

![The cursor in the Miami branch frames both Boston and Miami branches and their shared sort.](.github/assets/fork/union-all.png)

</details>

### 3. Separate complete statements with a blank line

Leave out the first two semicolons. Put the cursor in the Denver query and
press **Ctrl+Enter**. Only the three Denver orders appear. A blank line can
separate two complete statements, but a blank line before a `WHERE` clause
keeps the filter attached.

![The Denver SELECT is outlined between the Boston query and a final count.](.github/assets/fork/blank-lines.png)

<details>
<summary>Run two queries with a partial selection</summary>

```sql
SELECT customer, amount
FROM orders
WHERE city = 'Boston'

SELECT customer, amount
FROM orders
WHERE city = 'Denver'

SELECT COUNT(*) FROM orders;
```

Drag from the middle of line 2 into line 6. The blue fill shows your selection.
The outline extends it to both complete statements. A selection inside a
single statement runs exactly as selected.

![A selection starts and ends inside two queries. The outline extends to both statement boundaries.](.github/assets/fork/expanded-selection.png)

Run the selection. You get two results, four Boston orders and three Denver
orders. The final count stays out of the batch.

![The two selected queries have separate timings and result tabs. The count has no timing.](.github/assets/fork/batch.png)

</details>

### 4. Spot an implied semicolon

The faint `;` after `'Paid'` marks a boundary the editor inferred. Compare it
with the semicolon typed after `'Pending'`. Copy the text and only the
semicolons you typed go to the clipboard.

![The first SELECT ends in a faint semicolon. The second and third have explicit semicolons.](.github/assets/fork/implied-semicolon.png)

### 5. Keep the run controls and open transactions in sight

The bar above the SQL puts **Run**, **Cancel**, **Explain**, **Save** and the
row limit together. Switch **Tx** to **Manual** to see the orange strip, the
**Transaction open** label and a dot on each query tab sharing that session.
The indicators turn red if the transaction requires a rollback.

![The run bar shows Transaction open, Commit and Roll back. Orange dots identify three query tabs sharing the transaction.](.github/assets/fork/open-transaction.png)

<details>
<summary>See the controls during a running query</summary>

While a query is running, the elapsed time and fetched row count appear
beside **Cancel**.

![A running recursive query with the row count and timer next to Cancel.](.github/assets/fork/running.png)

</details>

### 6. Read the time and row count for each statement

Run both queries together. Each gets its own check mark, elapsed time and row
count at the end of the statement. Editing that statement clears its mark.

![The city totals query returned five rows and the Boston query returned four, each with its own duration.](.github/assets/fork/statement-times.png)

### 7. Jump to a result or spot an error

Click the check mark beside a statement to bring its result forward without
running it again. If a statement fails, a red mark shows the first line of
the error. When the database reports a position, the editor underlines the
offending text. Here, the sample table has no `discount` column.

![SQLite reports no such column: discount, and discount is underlined in the SELECT list.](.github/assets/fork/inline-error.png)

<details>
<summary>Switch between two results by clicking their marks</summary>

Select both queries and press **Ctrl+Enter**.

```sql
SELECT city, SUM(amount) AS revenue
FROM orders
GROUP BY city
ORDER BY revenue DESC;

SELECT customer, amount
FROM orders
WHERE city = 'Boston'
ORDER BY amount DESC;
```

The first result shows revenue by city.

![The first result tab shows five cities, led by Denver with 990.](.github/assets/fork/first-result.png)

Click the second check mark. The grid now shows Boston customers. The cursor
and both timings stay where they were.

![The second result tab shows Logan, Avery, Harper and Drew.](.github/assets/fork/second-result.png)

</details>

### 8. Preview query parameters

Run this query and enter `'Boston'` for `city` and `150` for `minimum`. The
preview updates as you type. Values go into the SQL exactly as entered, so
include the quotes around strings. An empty field leaves its placeholder intact.

```sql
SELECT customer, city, amount
FROM orders
WHERE city = :city
  AND amount >= ${minimum}
ORDER BY amount DESC;
```

![The Parameters dialog shows Boston and 150 in the SQL preview while the editor still contains both placeholders.](.github/assets/fork/parameters.png)

<details>
<summary>See the three matching orders</summary>

The editor keeps the placeholders. The app remembers values by name in
memory until you quit.

![The original query and three Boston orders with amounts of 520, 180 and 150.](.github/assets/fork/parameter-results.png)

</details>

## Results grid

Use this query for the search and selection examples.

```sql
SELECT id, customer, city, category, amount, status
FROM orders
ORDER BY id;
```

### 9. Find text in loaded results

Click a cell, press **Ctrl+F** and type `boston`. Press **Enter** to move to
the next match or **Shift+Enter** to go back. **Esc** returns focus to the
grid. The search ignores case and checks visible columns in the rows already
loaded. It sends no SQL.

![The search for boston highlights Boston in the city column and selects match 2 of 4, order 1004.](.github/assets/fork/find-next.png)

<details>
<summary>Go back to the first match</summary>

**Ctrl+G** and **Ctrl+Shift+G** also move forward and backward. Use a database
filter to search beyond the loaded page.

![The previous match is order 1001, the first of four Boston orders.](.github/assets/fork/find-previous.png)

</details>

### 10. Calculate totals for a selection

Click the first amount, **180**, then hold **Shift** and click the fifth,
**270**. The status bar shows **Count 5 · Sum 1130 · Avg 226 · Min 120 · Max 320**.

![Five highlighted amounts and their count, sum, average, minimum and maximum in the status bar.](.github/assets/fork/selection-stats.png)

Count includes all non-null cells. The other calculations use numeric values.
They use the values fetched from the database, before pending edits.

### 11. Review or discard pending edits above the grid

Open the `orders` table in **Classic** mode and change the amount for order
1001 from 180 to 195. The bar above the grid counts pending edits and puts
**Discard** and **Preview & apply…** next to them. In **Row** mode, the save
action reads **Save row**.

![One pending edit above the orders grid. Order 1001 shows 195 and the bar offers Discard and Preview and apply.](.github/assets/fork/pending-edit.png)

### 12. Copy the SQL before applying it

Choose **Preview & apply…** and click **Copy SQL**. You can paste the proposed
statement into another editor while the review stays open. Only **Run**
applies the change from this dialog.

![The Apply edits dialog shows an UPDATE for order 1001 and separate Copy SQL, Cancel and Run buttons.](.github/assets/fork/copy-sql.png)

<details>
<summary>Check what was copied and leave the sample data unchanged</summary>

The clipboard contains the exact statement shown in the review.

```sql
UPDATE "main"."orders" SET "amount" = '195' WHERE "id" = '1001';
```

Click **Cancel**, then **Discard**. Order 1001 still has its original amount.

![The pending edits bar is gone and order 1001 shows 180 again.](.github/assets/fork/discard-edit.png)

</details>

## Tabs and connections

### 13. Name a query tab without saving a file

Double-click an untitled query tab or choose **Rename tab…** in the command
palette. Type `Revenue by city` and press **Enter**.

![The Rename tab prompt contains Revenue by city.](.github/assets/fork/rename-tab.png)

The name survives a restart. Clear the name to restore automatic numbering.
Tabs backed by files keep the file name.

![Revenue by city next to two automatically numbered query tabs and the orders table.](.github/assets/fork/named-tab.png)

### 14. Pick a custom connection color

Edit a connection and click the palette icon beside the seven preset colors.
Pick a swatch or enter a hex color, then save the connection.

![The connection form shows the custom palette and a purple hex value.](.github/assets/fork/color-picker.png)

<details>
<summary>Fine-tune the color and see it on the connection</summary>

The **HSLA** tab lets you adjust the color. The profile stores an RGB value
and the theme adjusts it for contrast.

![The HSLA panel shows hue, saturation and lightness controls.](.github/assets/fork/color-controls.png)

With title bar coloring enabled, the Sales connection now has a purple title bar.

![A purple title bar identifies the Sales connection.](.github/assets/fork/connection-color.png)

</details>

## Also in upstream

**Open a table or view from the editor.** Hold **Ctrl** and click `orders`
in the `FROM` clause. DBDelve opens the table preview in another tab and
leaves your SQL untouched.

![Holding Ctrl underlines orders in the FROM clause.](.github/assets/fork/relation-link.png)

![The orders preview opens beside the query tabs.](.github/assets/fork/orders-preview.png)

This shortcut started in this fork and landed upstream in
[PR #482](https://github.com/ShayanAbbas1/dbdelve/pull/482). It is separate
from the 14 changes above.

[Back to the project README](README.md#about-this-fork)
