# Recursive data types

**English** · [日本語](再帰する型の表現.md)

Historical design record. See the [language specification](../specification.md) for current behavior.

Accepted. Box makes single ownership and allocation visible and gives recursive fields a finite representation. A fixed arena with indices is an alternative when storage must be bounded. Check indices and capacity explicitly. Direct inline cycles remain invalid.

## Examples from the review

```text
enum Tree:
	Leaf(value Int)
	Branch(left Box{Tree}, right Box{Tree})
.
enum Chain:
	End
	Link(value Int, next Box{Chain})
.
```

```text
let left = try box(Tree.Leaf(18))
let right = try box(Tree.Leaf(24))
let tree = Tree.Branch(#left, #right)

let tail = try box(Chain.End)
let list = Chain.Link(18, #tail)
```

```text
enum TreeNode:
	Leaf(value Int)
	Branch(left NodeId, right NodeId)
.
enum ListNode:
	End
	Link(value Int, next NodeId)
.

let left = try !trees.insert(TreeNode.Leaf(18))
let right = try !trees.insert(TreeNode.Leaf(24))
let tree = try !trees.insert(TreeNode.Branch(left, right))

let tail = try !links.insert(ListNode.End)
let list = try !links.insert(ListNode.Link(18, tail))
```
