// No libc, allocator, firmware calls or writable global initializers.
// A slot is always assigned before use, including reused call frames.
typedef long long Int;
typedef unsigned long long UInt;
enum { NUMBER, BOOL, TEXT, BYTE, WORD, WIDE };
typedef struct { Int n; const unsigned char *bytes; int tag; } Value;
static Value cells[8192];

static void put(unsigned char c) {
    volatile unsigned *uart = (volatile unsigned *)0x09000000;
    while (uart[6] & 32u) {}
    uart[0] = c;
}
__attribute__((noreturn)) static void stop(const char *reason) {
    while (*reason) put(*reason++);
    put('\n');
    for (;;) __asm__ volatile("wfe");
}
static void print_value(Value x) {
    if (x.tag == TEXT) {
        for (Int i = 0; i < x.n; ++i) put(x.bytes[i]);
    } else if (x.tag == BOOL) {
        const char *s = x.n ? "true" : "false";
        while (*s) put(*s++);
    } else {
        UInt n = (UInt)x.n;
        if (x.tag == NUMBER && x.n < 0) { put('-'); n = 0 - n; }
        char digits[20];
        unsigned count = 0;
        do { digits[count++] = '0' + n % 10; n /= 10; } while (n);
        while (count) put(digits[--count]);
    }
    put('\n');
}
static Value number(Int n) { return (Value){n, 0, NUMBER}; }
static Value boolean(int b) { return (Value){b, 0, BOOL}; }
static int equal(Value a, Value b) {
    if (a.n != b.n) return 0;
    if (a.tag == TEXT)
        for (Int i = 0; i < a.n; ++i)
            if (a.bytes[i] != b.bytes[i]) return 0;
    return 1;
}
#define CHECKED(name, op) static Int name(Int a, Int b) { \
    Int n; if (__builtin_##op##_overflow(a,b,&n)) stop("R_OVERFLOW"); return n; }
CHECKED(add, add)
CHECKED(sub, sub)
CHECKED(mul, mul)
static Int divide(Int a, Int b, int remainder) {
    if (!b) stop("R_ZERO");
    if (a == (-9223372036854775807LL - 1) && b == -1) stop("R_OVERFLOW");
    return remainder ? a % b : a / b;
}
static Int power(Int a, Int b) {
    if (b < 0) stop("R_EXPONENT");
    Int result = 1;
    while (b) {
        if (b & 1) result = mul(result, a);
        b >>= 1;
        if (b) a = mul(a, a);
    }
    return result;
}
static Int shift(Int a, Int b, int right) {
    if ((UInt)b >= 64) stop("R_SHIFT");
    return right ? (a >> b) : (Int)((UInt)a << b);
}

// Keep the width on unsigned values so ordinary expressions around a
// register access retain the same overflow and conversion rules as the VM.
static Value narrow(UInt n, int tag) {
    if ((tag == BYTE && n > 255) || (tag == WORD && n > 0xffffffffULL))
        stop("R_OVERFLOW");
    return (Value){(Int)n, 0, tag};
}
static Value convert_number(Value a, int tag) {
    if (a.n < 0 && ((a.tag == NUMBER) != (tag == NUMBER))) stop("R_OVERFLOW");
    return narrow((UInt)a.n, tag);
}
enum Operation {
    OP_Add, OP_Sub, OP_Mul, OP_Div, OP_Rem, OP_Pow, OP_BitAnd, OP_BitOr,
    OP_Xor, OP_Shl, OP_Shr, OP_Eq, OP_Ne, OP_Lt, OP_Le, OP_Gt, OP_Ge
};
static Value unsigned_op(enum Operation op, Value a, Value b) {
    UInt x = (UInt)a.n, y = (UInt)b.n, r = 0;
    int bits = a.tag == BYTE ? 8 : a.tag == WORD ? 32 : 64;
    switch (op) {
        case OP_Add: if (__builtin_add_overflow(x,y,&r)) stop("R_OVERFLOW"); break;
        case OP_Sub: if (__builtin_sub_overflow(x,y,&r)) stop("R_OVERFLOW"); break;
        case OP_Mul: if (__builtin_mul_overflow(x,y,&r)) stop("R_OVERFLOW"); break;
        case OP_Div: case OP_Rem:
            if (!y) stop("R_ZERO");
            r = op == OP_Div ? x/y : x%y;
            break;
        case OP_Pow:
            r = 1;
            while (y) {
                if ((y & 1) && __builtin_mul_overflow(r,x,&r)) stop("R_OVERFLOW");
                y >>= 1;
                if (y && __builtin_mul_overflow(x,x,&x)) stop("R_OVERFLOW");
            }
            break;
        case OP_Shl: case OP_Shr:
            if (y >= bits) stop("R_SHIFT");
            r = op == OP_Shr ? x >> y : (x << y) & (~0ULL >> (64-bits));
            break;
        case OP_BitAnd: r=x&y; break;
        case OP_BitOr: r=x|y; break;
        case OP_Xor: r=x^y; break;
        case OP_Eq: return boolean(x==y);
        case OP_Ne: return boolean(x!=y);
        case OP_Lt: return boolean(x<y);
        case OP_Le: return boolean(x<=y);
        case OP_Gt: return boolean(x>y);
        case OP_Ge: return boolean(x>=y);
    }
    return narrow(r,a.tag);
}
