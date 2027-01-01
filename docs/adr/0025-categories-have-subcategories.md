# Categories have subcategories

There are categories and subcategories, two levels and no more. Both are the user's to add, rename and remove, and a subcategory is optional: a payee or a payment can stand on the category itself. This supersedes the part of ADR 0016 that rejected subcategories. The rest stands: a category belongs to a payee, there are no rules the user writes, and nothing worked out is stored.

Ten categories of one level left much unplaced and said too little of the rest. In the replaced app's data 34% of payments were unplaced, and "Home and bills" or "Travel and transport" did not answer where the money goes. Opening a category to read its payees, as 0016 had it, means adding them up by eye.

## What follows from it

- A choice is still one id, of a category or a subcategory. Removing one says where its payments go, as before; removing a category takes its subcategories with it.
- Whether it counts as spent is said of the category only.
- More can be told without asking: how a payment was made, a finer brand, and a clear word in the payer's note on that one payment. None is a rule the user writes, and the user's own choice comes first.
- The ten of before became the new list once. Their ids follow as a removed category's payments do, so no choice was rewritten.

## Considered

- **More categories of one level**: rejected. A list of forty cannot be read in a chart or picked from.
- **More than two levels**: rejected. Nothing asked for a third, and every view would have to fold it.
