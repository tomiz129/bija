# Initial language proposal

**English** · [日本語](初期言語仕様書.md)

Historical draft. Earlier spellings, including braces around blocks, are retained for comparison. Use the [current specification](specification.md) for programs.

## Shared core

The draft connects lexical structure, declarations, explicit numeric conversions and checked arithmetic to a common model for both profiles. Branches, iteration, functions and generic data types form the core. Use typed absence and error results to make recovery visible. Track ownership, exclusive mutation and lifetime relationships so resources can be released deterministically.

## Environment boundaries

Application code uses safe interfaces. System code must isolate operations requiring hardware access and make allocation constraints explicit. Modules define public contracts. A safe API still depends on correct resource management and service authorization. Pipelines and tasks must preserve the lifetime of their inputs.

## Draft examples in original order

```text
fn main() {
    print("Hello, world!")
}
```

```text
let name = "Alice"
let age = 25

var count = 0
count += 1

let price: Float = 1200.5
const PageSize: Size = 4096
```

```text
let numbers = [1, 2, 3, 4, 5]
let point = (10, 20)
```

```text
// Application
var scores = try Map<String, Int>.create()
try scores.insert(try String.from("Alice"), 100)
```

```text
// System
var scores = try Map<String, Int>.create(allocator: allocator)
try scores.insert(
    try String.from("Alice", allocator: allocator),
    100
)
```

```text
fn add(a: Int, b: Int) -> Int {
    return a + b
}

let double = fn(x: Int) => x * 2
```

```text
when:
	score >= 80:
		print("Pass")
	default:
		print("Fail")
.

for item in items {
    print(item)
}

while count < 10 {
    count += 1
}
```

```text
struct User {
    id: UInt
    name: String
    active: Bool = true
}
```

```text
let user = User(
    id: 1,
    name: try String.from("Alice")
)
```

```text
struct Rectangle {
    width: Float
    height: Float

    fn area(self: borrow Self) -> Float {
        return self.width * self.height
    }
}
```

```text
enum Shape {
    Circle(radius: Float)
    Rectangle(width: Float, height: Float)
    Triangle(base: Float, height: Float)
}

fn area(shape: borrow Shape) -> Float {
    return match shape {
        Circle(r) => 3.14159 * r * r
        Rectangle(w, h) => w * h
        Triangle(b, h) => b * h / 2
    }
}
```

```text
struct Pair<A, B> {
    first: A
    second: B
}

interface Drawable {
    fn draw(self: borrow Self, canvas: borrow mut Canvas)
}

impl Drawable for Rectangle {
    fn draw(self: borrow Self, canvas: borrow mut Canvas) {
        canvas.drawRectangle(self.width, self.height)
    }
}
```

```text
fn inspect(user: borrow User) {
    print(user.name)
}

fn rename(user: borrow mut User, name: String) {
    user.name = name
}

fn consume(user: User) {
    // userの所有権を受け取る
}
```

```text
var user = User(id: 1, name: try String.from("Alice"))

inspect(borrow user)
rename(borrow mut user, try String.from("Bob"))
consume(user)

// ここからuserの利用はコンパイルエラー
```

```text
fn first<T>(items: borrow Slice<T>) -> Option<borrow T>
    from items
{
    return items.get(0)
}
```

```text
fn invalid() -> borrow Int {
    let value = 42
    return borrow value
}
```

```text
fn createBuffer(
    allocator: borrow Allocator,
    size: Size
) -> Result<Buffer, AllocationError>
    from allocator
{
    return allocator.allocate(size)
}
```

```text
fn createBuffer(size: Size) -> Result<Buffer, AllocationError> {
    return Buffer.create(size)
}
```

```text
enum Option<T> {
    Some(T)
    None
}

enum Result<T, E> {
    Ok(T)
    Err(E)
}
```

```text
enum MathError {
    DivisionByZero
}

fn divide(a: Float, b: Float) -> Result<Float, MathError> {
    if b == 0 {
        return Err(MathError.DivisionByZero)
    }

    return Ok(a / b)
}

fn calculate() -> Result<Float, MathError> {
    let result = try divide(10, 2)
    return Ok(result * 100)
}
```

```text
match divide(10, 2) {
    Ok(value) => print(value)
    Err(error) => print(error)
}
```

```text
fn absolute(value: Float) -> Float
    requires isFinite(value)
    ensures result >= 0
{
    if value < 0 {
        return -value
    }
    return value
}
```

```text
when target.arch == ARM64 {
    fn initialize() {
        // ARM64向け処理
    }
}
```

```text
const PageSize: Size = 4096
const BufferSize = PageSize * 16
```

```text
unsafe fn readRegister(address: Address) -> U32 {
    unsafe {
        return hardware.readVolatile<U32>(address)
    }
}
```

```text
async fn loadData(url: borrow Url) -> Result<Data, NetworkError> {
    let data = try await fetch(url)
    return Ok(data)
}
```

```text
async fn refresh() -> Result<Unit, RefreshError> {
    parallel {
        try await loadUsers()
        try await loadProducts()
        try await loadOrders()
    }
    return Ok(())
}
```

```text
import system.memory
import data.json

pub fn initialize() {
    // ...
}
```

```text
struct User {
    id: UInt
    name: String
    active: Bool = true
}

let json = try JSON.encode(borrow user)
```

```text
let entries = try files(directory)

entries
    |> filter(fn(f) => f.size > 1000000)
    |> map(fn(f) => f.name)
```

```text
fn largeFiles(directory: borrow ReadableDirectory)
    -> Result<List<FileInfo>, FileError>
{
    let entries = try files(directory)
    return entries.filterOwned(fn(f) => f.size > 1000000)
}
```

```text
import ui

struct Counter {
    count: Int = 0
}

enum Action {
    Increment
    Reset
}

fn view(state: borrow Counter) -> View {
    return Column([
        Text(state.count),
        Button("Increase", action: Action.Increment),
        Button("Reset", action: Action.Reset)
    ])
}

fn update(state: borrow mut Counter, action: Action) {
    match action {
        Increment => state.count += 1
        Reset => state.count = 0
    }
}
```

```text
test "addition" {
    assert add(2, 3) == 5
}
```

```ebnf
module        = { importDecl | declaration } ;
importDecl    = "import" path newline ;
declaration   = [ "pub" ] ( functionDecl | structDecl | enumDecl
                | interfaceDecl | implDecl | constDecl | testDecl | whenDecl ) ;
functionDecl  = [ "unsafe" ] [ "async" ] "fn" ident [ generics ]
                "(" [ parameters ] ")" [ "->" type ]
                [ lifetimeClause ] { contract } block ;
parameters    = parameter { "," parameter } [ "," ] ;
parameter     = ident ":" type ;
generics      = "<" ident { "," ident } ">" ;
type          = [ "borrow" [ "mut" ] ] ( qualifiedType | tupleType | functionType ) ;
qualifiedType = path [ "<" genericArguments ">" ] ;
contract      = ( "requires" | "ensures" ) expression ;
lifetimeClause = "from" ident ;
block         = "{" { statement } "}" ;
statement     = binding | returnStmt | ifStmt | forStmt | whileStmt
                | matchStmt | assertStmt | expressionStmt | assignment ;
binding       = ( "let" | "var" ) ident [ ":" type ] "=" expression ;
testDecl      = "test" string block ;
whenDecl      = "when" expression "{" { declaration } "}" ;
```

```text
source
  -> lexer -> parser -> AST
  -> name/module resolution
  -> typed representation
  -> ownership/borrow/lifetime analysis
  -> profile/effect/capability boundary checks
  -> intermediate representation
  -> optimization (preserves checked semantics)
  -> machine code / REPL execution backend
  -> linker / package / runtime
```
