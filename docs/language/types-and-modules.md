# Types and modules

**English** · [日本語](型とモジュール.md)

These design examples illustrate the intended boundaries. Check the [current specification](../specification.md) for accepted forms.

## Records and methods

Use named fields and distinguish read access from operations that can change the receiver. Check unknown, missing, duplicate and incorrectly typed fields at construction.

```text
struct Rectangle:
	width Int
	height Int
	visible Bool = true

	fn area(self) Int:
		return self.width * self.height
	.
.

let panel = Rectangle(width = 12, height = 8)
print(panel.visible)
print(panel.area())
```

## Variants

Use one constructor per alternative. Bind payloads inside their matching arm and check coverage.

```text
enum Delivery:
	Pickup
	Shipping(fee Int)
.

fn cost(method Delivery) Int:
	match method:
		Delivery.Pickup:
			return 0
		Delivery.Shipping(fee):
			return fee
	.
.
```

## Generic definitions

Check the same operation at more than one type. A generic function returning an owned non-copyable value needs an owned input. Older identity examples illustrate syntax alone.

```text
struct Pair{T}:
	first T
	second T
.

fn identity{T}(value #T) T:
	return #value
.

let point = Pair{Int}(first = 2, second = 3)
let x = identity{Int}(point.first)
```

## Modules

Expose only the declarations needed by callers. Test private access, missing names, cycles and conflicting imports separately.

```text
import geometry

fn main():
	print(geometry.square_area(5))
.
```
