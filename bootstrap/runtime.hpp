// Host support for programs translated by bootstrap/compiler.bija.
// No source parser, code generator or call to the original compiler lives here.
#pragma once
#include <algorithm>
#include <concepts>
#include <tuple>
#include <map>
#include <set>
#include <string_view>
#include <charconv>
#include <memory>
#include <cstdint>
#include <iostream>
#include <limits>
#include <optional>
#include <stdexcept>
#include <string>
#include <utility>
#include <variant>
#include <vector>

using String = std::string;
[[noreturn]] inline void trap(const char *what) { throw std::runtime_error(what); }

// Native functions use the operating system stack, including during unwinding.
struct CallDepth {
    static inline thread_local unsigned active = 0;
    CallDepth() {
        if (active >= 512) trap("R_STACK");
        ++active;
    }
    ~CallDepth() { --active; }
};

template<class T> struct Number {
    T n;
    explicit constexpr Number(T x) : n(x) {}
    template<class U> explicit(!std::same_as<U,std::int64_t>) Number(Number<U> x) {
        if (!std::in_range<T>(x.n)) trap("integer conversion out of range");
        n = static_cast<T>(x.n);
    }
    auto operator<=>(const Number &) const = default;
    Number operator+(Number b) const {
        T r;
        if (__builtin_add_overflow(n, b.n, &r)) trap("[R_OVERFLOW] 整数型の範囲を超えました");
        return Number(r);
    }
    Number operator-(Number b) const {
        T r;
        if (__builtin_sub_overflow(n, b.n, &r)) trap("[R_OVERFLOW] 整数型の範囲を超えました");
        return Number(r);
    }
    Number operator*(Number b) const {
        T r;
        if (__builtin_mul_overflow(n, b.n, &r)) trap("[R_OVERFLOW] 整数型の範囲を超えました");
        return Number(r);
    }
    Number operator-() const { return Number(0) - *this; }
    void check_div(Number b) const {
        if (!b.n) trap("[R_ZERO] 0 では割れません");
        if (std::is_signed_v<T> && n == std::numeric_limits<T>::min() && b.n == T(-1)) trap("[R_OVERFLOW] 整数型の範囲を超えました");
    }
    Number operator/(Number b) const { check_div(b); return Number(n / b.n); }
    Number operator%(Number b) const { check_div(b); return Number(n % b.n); }
    Number operator~() const { return Number(static_cast<T>(~n)); }
    Number operator&(Number b) const { return Number(n & b.n); }
    Number operator|(Number b) const { return Number(n | b.n); }
    Number operator^(Number b) const { return Number(n ^ b.n); }
    Number operator<<(Number<std::int64_t> b) const {
        if (b.n<0 || b.n>=std::int64_t(sizeof(T)*8)) trap("[R_SHIFT] シフト量は 0 以上、整数型のビット幅未満にしてください");
        return Number(static_cast<T>(static_cast<std::uint64_t>(n)<<b.n));
    }
    Number operator>>(Number<std::int64_t> b) const {
        if (b.n<0 || b.n>=std::int64_t(sizeof(T)*8)) trap("[R_SHIFT] シフト量は 0 以上、整数型のビット幅未満にしてください");
        return Number(n>>b.n);
    }
    void operator*=(Number b) { *this = *this * b; }
    void operator/=(Number b) { *this = *this / b; }
    void operator%=(Number b) { *this = *this % b; }
    void operator+=(Number b) { *this = *this + b; }
    void operator-=(Number b) { *this = *this - b; }
};

using Int = Number<std::int64_t>;
using I8 = Number<std::int8_t>;
using I16 = Number<std::int16_t>;
using I32 = Number<std::int32_t>;
using U8 = Number<std::uint8_t>;
using U16 = Number<std::uint16_t>;
using U32 = Number<std::uint32_t>;
using U64 = Number<std::uint64_t>;
template<class T> Number<T> power(Number<T> base, Int exp) {
    if (exp.n < 0) trap("[R_EXPONENT] 整数の累乗には 0 以上の指数が必要です");
    Number<T> value(1);
    while (exp.n) {
        if (exp.n & 1) value *= base;
        exp.n >>= 1;
        if (exp.n) base *= base;
    }
    return value;
}
template<class T, class U> T convert(Number<U> x) { return T(x); }
template<class T> concept Integer = requires(T value) { value.n; };
template<class T> concept Equatable = Integer<T> || std::same_as<T,bool> || std::same_as<T,String>;

template<class T> String text(Number<T> i) { return std::to_string(i.n); }
inline String text(bool b) { return b ? "true" : "false"; }
inline String text(const String &s) { return s; }
template<class T> void f_print(const T &x) {
    std::cout << text(x) << '\n';
    if (!std::cout) trap("stdout write failed");
}
template<std::same_as<bool> T> bool bija_condition(T x) { return x; }
inline bool bija_not(bool x) { return !x; }

template<class T> struct Some { T value; };
struct Empty {};
constexpr Empty None{};
template<class T> struct Option {
    std::optional<T> data;
    Option(Empty) {}
    Option(Some<T> x) : data(std::move(x.value)) {}
    bool is_Some() const { return data.has_value(); }
    bool is_None() const { return !data; }
    const T &get_Some() const { return data.value(); }
};
template<class T> struct Ok { T value; };
template<class T> struct Err { T value; };
template<class T, class E> struct Result {
    std::variant<T,E> data;
    template<class U> Result(Ok<U> x) : data(std::in_place_index<0>, std::move(x.value)) {}
    Result(Err<E> x) : data(std::in_place_index<1>, std::move(x.value)) {}
    bool is_Ok() const { return data.index() == 0; }
    bool is_Err() const { return data.index() == 1; }
    const T &get_Ok() const { return std::get<0>(data); }
    const E &get_Err() const { return std::get<1>(data); }
};

// Validate UTF-8 before interpreting external bytes as source text.
inline bool utf8(const String &s) {
    size_t i = 0;
    while (i < s.size()) {
        unsigned char lead = s[i++];
        if (lead < 128) continue;
        if (lead < 0xc2 || lead > 0xf4) return false;
        int count = lead < 0xe0 ? 1 : lead < 0xf0 ? 2 : 3;
        if (s.size() - i < static_cast<size_t>(count)) return false;
        unsigned char next = s[i];
        if ((lead == 0xe0 && next < 0xa0) || (lead == 0xed && next > 0x9f) ||
            (lead == 0xf0 && next < 0x90) || (lead == 0xf4 && next > 0x8f)) return false;
        while (count--) if ((s[i++] & 0xc0) != 0x80) return false;
    }
    return true;
}
inline Result<Option<String>,String> f_read_line() {
    String s;
    if (!std::getline(std::cin, s)) {
        if (std::cin.eof() && !std::cin.bad()) return Ok{Option<String>(None)};
        return Err{String("input error")};
    }
    if (!std::cin.eof() && !s.empty() && s.back() == '\r') s.pop_back();
    if (!utf8(s)) return Err{String("invalid UTF-8")};
    return Ok{Option<String>(Some{std::move(s)})};
}
inline Int char_count(const String &s) {
    return Int(std::count_if(s.begin(), s.end(), [](char c){ return (c & 0xc0) != 0x80; }));
}
inline Option<String> char_at(const String &s, Int index) {
    if (index.n < 0) return None;
    size_t i = 0;
    while (i < s.size()) {
        size_t start = i++;
        while (i < s.size() && (s[i] & 0xc0) == 0x80) ++i;
        if (!index.n--) return Some{s.substr(start, i - start)};
    }
    return None;
}

template<class T> struct Vec {
    std::shared_ptr<std::vector<T>> items;
    Vec(std::initializer_list<T> list) : items(std::make_shared<std::vector<T>>(list)) {}
    Vec(const Vec& v) : items(std::make_shared<std::vector<T>>(*v.items)) {}
    Vec& operator=(const Vec &v) {
        items = std::make_shared<std::vector<T>>(*v.items);
        return *this;
    }
    void update(Int i, T value) { items->at(i.n) = std::move(value); }
    Int length() const { return Int(items->size()); }
    T& edit(Int i) requires (!std::same_as<T, bool>) {
        if (i.n < 0 || i >= length()) trap("R_INDEX");
        return items->at(i.n);
    }
    T at(Int index) const { return items->at(index.n); }
    bool contains(const T &v) const {
        return std::find(items->begin(), items->end(), v) != items->end();
    }
    Option<T> get(Int index) const {
        if (index.n < 0 || index.n >= length().n) return None;
        return Some<T>{at(index)};
    }
    void push(T item) { items->push_back(std::move(item)); }
    Option<T> pop() {
        if (items->empty()) return None;
        T val = std::move(items->back());
        items->pop_back();
        return Some<T>{std::move(val)};
    }
    auto begin() const { return items->begin(); }
    auto end() const { return items->end(); }
};
struct Range {
    Int pos, last, step;
    bool done;
    Range begin() const { return *this; }
    bool end() const { return true; }
    bool operator!=(bool) const { return !done; }
    Int operator*() const { return pos; }
    void operator++() {
        if (pos == last) done = true;
        else pos += step;
    }
};
inline Range bija_range(Int a, Int b) { return {a,b,Int(a>b ? -1 : 1),false}; }
inline Range f_range(Int a, Int b) { return {a,b,Int(1),a>b}; }

// Mutable arguments must be marked on both sides of the call.
template<class T> struct Mutable { T &ref; };
template<class T> requires (!std::is_const_v<T>)
Mutable<T> change(T &ref) { return {ref}; }

// Capturing by reference preserves the values at scope exit. A trap
// terminates the program without starting additional deferred actions.
template<class Action> struct Cleanup {
    Action invoke;
    ~Cleanup() noexcept(false) {
        if (!std::uncaught_exceptions()) invoke();
    }
};

inline Vec<String> command_args{};
inline void bija_args(int argc, char **argv) {
    for (int i = 1; i < argc; ++i) {
        if (!utf8(argv[i])) trap("invalid UTF-8 argument");
        command_args.push(argv[i]);
    }
}
inline Vec<String> f_args() { return command_args; }

inline Result<Int,String> f_parse_int(const String &s) {
    auto p = s.data(), end = p + s.size();
    if (p != end && *p == '+' && p+1 != end && p[1] != '-') ++p;
    std::int64_t n;
    auto r = std::from_chars(p, end, n);
    if (r.ec == std::errc::result_out_of_range)
        return Err{String("Int の範囲外です")};
    if (r.ec != std::errc() || r.ptr != end)
        return Err{String("10進整数が必要です")};
    return Ok{Int(n)};
}
inline Option<Int> f_checked_add(Int a, Int b) {
    std::int64_t n;
    if (__builtin_add_overflow(a.n,b.n,&n)) return None;
    return Some{Int(n)};
}

inline Result<Option<Vec<String>>,String> f_read_csv_row() {
    enum State { Start, Plain, Quoted, Closed };
    State state = Start;
    Vec<String> fields{};
    String field, line;
    while (std::getline(std::cin, line)) {
        if (!utf8(line)) return Err{String("UTF-8 の入力を読み取れません")};
        bool lf = !std::cin.eof();
        bool cr = lf && !line.empty() && line.back() == '\r';
        if (cr) line.pop_back();
        for (char c : line) {
            if (state == Quoted) {
                if (c == '"') state = Closed;
                else field.push_back(c);
            } else if (c == ',') {
                fields.push(std::move(field));
                field.clear();
                state = Start;
            } else if (c == '"') {
                if (state == Plain) return Err{String("CSV の引用符は項目の先頭に書いてください")};
                if (state == Closed) field.push_back(c);
                state = Quoted;
            } else {
                if (state == Closed) return Err{String("CSV の閉じ引用符の後には区切りが必要です")};
                field.push_back(c);
                state = Plain;
            }
        }
        if (state != Quoted) {
            fields.push(std::move(field));
            return Ok{Some{std::move(fields)}};
        }
        if (cr) field.push_back('\r');
        if (lf) field.push_back('\n');
    }
    if (std::cin.bad()) return Err{String("UTF-8 の入力を読み取れません")};
    if (state == Quoted) return Err{String("CSV の引用符が閉じていません")};
    return Ok{None};
}
inline bool bija_contains(const String &s, const String &needle) {
    return s.find(needle) != String::npos;
}
template<class C, class T> requires requires(const C &c, const T &v) { c.contains(v); }
bool bija_contains(const C &c, const T &v) { return c.contains(v); }

inline Vec<String> bija_split(const String &s, const String &sep) {
    if (sep.empty()) trap("empty separator");
    Vec<String> result{};
    size_t start = 0;
    for (;;) {
        auto end = s.find(sep, start);
        result.push(s.substr(start, end-start));
        if (end == String::npos) return result;
        start = end + sep.size();
    }
}
inline String bija_trim(const String &s) {
    size_t start = s.size(), end = 0;
    for (size_t i = 0; i < s.size();) {
        auto before = i;
        unsigned char c = s[i++];
        unsigned cp = c < 128 ? c : c < 224 ? c & 31 : c < 240 ? c & 15 : c & 7;
        while (i < s.size() && (s[i] & 192) == 128) cp = cp * 64 + (s[i++] & 63);
        if ((cp >= 9 && cp <= 13) || cp == 32 || cp == 133 || cp == 160 ||
            cp == 0x1680 || (cp >= 0x2000 && cp <= 0x200a) || cp == 0x2028 ||
            cp == 0x2029 || cp == 0x202f || cp == 0x205f || cp == 0x3000) continue;
        start = std::min(start,before);
        end = i;
    }
    return end ? s.substr(start,end-start) : String{};
}
inline Int byte_count(const String &s) { return Int(s.size()); }
inline Option<Int> byte_at(const String &s, Int i) {
    if (i.n < 0 || size_t(i.n) >= s.size()) return None;
    return Some{Int(static_cast<unsigned char>(s[i.n]))};
}
template<class T> Int bija_length(const Vec<T>& items) { return items.length(); }

#ifdef BIJA_ICU
#include <unicode/ubrk.h>
#include <unicode/utext.h>
// With a UTF-8 UText the boundary positions are byte offsets.
inline Int graphemes(const String &s, Int wanted, Option<String> &part) {
    if (s.size() > INT32_MAX) trap("text too long for ICU");
    UErrorCode status = U_ZERO_ERROR;
    std::unique_ptr<UText,decltype(&utext_close)> input(
        utext_openUTF8(nullptr,s.data(),s.size(),&status),utext_close);
    std::unique_ptr<UBreakIterator,decltype(&ubrk_close)> iter(
        ubrk_open(UBRK_CHARACTER,"root",nullptr,0,&status),ubrk_close);
    if (U_FAILURE(status)) trap("cannot create grapheme iterator");
    ubrk_setUText(iter.get(),input.get(),&status);
    if (U_FAILURE(status)) trap("cannot segment text");
    int32_t start = ubrk_first(iter.get());
    Int count(0);
    for (;;) {
        int32_t end = ubrk_next(iter.get());
        if (end == UBRK_DONE) return count;
        if (count == wanted) {
            part = Some{s.substr(start,end-start)};
            return count;
        }
        start = end;
        ++count.n;
    }
}
inline Int bija_length(const String &s) {
    Option<String> unused(None);
    return graphemes(s, Int(-1), unused);
}
inline Option<String> bija_at(const String &s, Int index) {
    Option<String> part(None);
    if (index.n >= 0) graphemes(s,index,part);
    return part;
}
#endif

// An aggregate initializes arguments in source order. Name lookup happens
// only after the expressions, including nested calls, have finished.
template<size_t N> struct Name {
    char data[N];
    constexpr Name(const char (&s)[N]) { std::copy_n(s,N,data); }
    constexpr std::string_view view() const { return {data,N-1}; }
};
template<Name Key, class T> struct Field {
    static constexpr auto key = Key;
    T value;
};
template<Name Key, class T> auto field(T value) {
    return Field<Key,T>{std::move(value)};
}
// Only generated named-argument wrappers construct this tag.
struct E_NAMED {};

template<class... Fields> struct Pack {
    std::tuple<Fields...> fields;
    template<Name Key> static constexpr int count =
        (0 + ... + int(Key.view() == Fields::key.view()));
    template<Name... Keys> static constexpr bool valid() {
        return ((count<Keys> <= 1) && ...) &&
            (0 + ... + count<Keys>) == sizeof...(Fields);
    }
    template<Name Key, size_t I = 0> auto take() {
        if constexpr (I == sizeof...(Fields)) {
            static_assert(I < sizeof...(Fields), "missing named argument");
        } else if constexpr (Key.view() == std::tuple_element_t<I,decltype(fields)>::key.view()) {
            return std::move(std::get<I>(fields).value);
        } else return take<Key,I+1>();
    }
    template<Name Key, class T> auto take(T fallback) {
        if constexpr (count<Key>) return take<Key>();
        else return fallback;
    }
    template<Name Key, class... D> auto first(D... defaults) {
        static_assert(count<Key> + count<""> <= 1, "duplicate first argument");
        if constexpr (count<"">) return take<"">();
        else return take<Key>(defaults...);
    }
};
template<class... F> Pack(std::tuple<F...>) -> Pack<F...>;

// Moving transfers the duty to run the resource's destructor.
struct Live {
    bool active = true;
    Live() = default;
    Live(const Live&) = delete;
    Live(Live&& source) : active(std::exchange(source.active,false)) {
        if (!active) trap("resource already moved");
    }
};

template<class T> const T& read_binding(const T& v) { return v; }
template<class T> T& read_binding(const Mutable<T>& v) { return v.ref; }

template<Equatable K, class V> struct Map {
    std::map<K,V> values;
    Map(std::initializer_list<std::pair<K,V>> initial) {
        for (auto &p : initial)
            if (!values.insert(p).second) trap("R_DUP");
    }
    bool mut_add(K key,V value) { return values.emplace(std::move(key),std::move(value)).second; }
    template<class P> bool named_mut_add(P p) {
        static_assert(P::template valid<"key","value">());
        return mut_add(p.template take<"key">(),p.template take<"value">());
    }
    bool mut_remove(const K &key) { return values.erase(key) != 0; }
    bool contains(const K &key) const { return values.contains(key); }
    const V& at(const K &key) const {
        if (!contains(key)) trap("R_KEY");
        return values.at(key);
    }
    void update(const K &key,V value) {
        if (!contains(key)) trap("R_KEY");
        values.at(key) = std::move(value);
    }
    Option<V> get(const K &key) const {
        if (!contains(key)) return None;
        return Some{at(key)};
    }
    struct Keys {
        typename std::map<K,V>::const_iterator it;
        void operator++() { ++it; }
        bool operator!=(const Keys& other) const { return it != other.it; }
        K operator*() const { return it->first; }
    };
    Keys begin() const { return {values.begin()}; }
    Keys end() const { return {values.end()}; }
};
template<Equatable K> struct Set {
    std::set<K> values;
    Set(std::initializer_list<K> initial): values(initial) {
        if (values.size()!=initial.size()) trap("R_DUP");
    }
    bool mut_add(K item) { return values.insert(std::move(item)).second; }
    bool mut_remove(const K& item) { return values.erase(item) != 0; }
    bool contains(const K& item) const { return values.contains(item); }
    auto begin() const { return values.begin(); }
    auto end() const { return values.end(); }
    Set f_union(const Set& other) const {
        Set result = *this;
        result.values.insert(other.begin(),other.end());
        return result;
    }
    Set f_intersection(const Set& other) const {
        Set result{};
        for (auto &x:values) if (other.contains(x)) result.mut_add(x);
        return result;
    }
    Set f_difference(const Set& other) const {
        Set result{};
        for (auto &x:values) if (!other.contains(x)) result.mut_add(x);
        return result;
    }
};
template<class K,class V> Int bija_length(const Map<K,V> &m) { return Int(m.values.size()); }
template<class K> Int bija_length(const Set<K>& s) { return Int(s.values.size()); }

template<class T> T snapshot(T values) { return values; }

template<class T, size_t N> struct Fixed : Vec<T> {
    Fixed(std::initializer_list<T> list) : Vec<T>(list) {
        if (list.size()!=N) trap("wrong array length");
    }
    void push(T) = delete;
    Option<T> pop() = delete;
};
template<class T, class... Rest> auto array_of(T first, Rest... rest) {
    return Fixed<T,1+sizeof...(Rest)>{first,rest...};
}
template<class T, bool Write> struct Slice {
    std::shared_ptr<std::vector<T>> storage;
    Int start, count;
    Slice(std::shared_ptr<std::vector<T>> s, Int a, Int n) : storage(s),start(a),count(n) {
        if (a.n < 0 || n.n < 0 || size_t(a.n) > s->size() || size_t(n.n) > s->size()-a.n)
            trap("R_SLICE");
    }
    template<bool W> requires (!Write && W)
    Slice(const Slice<T,W>& x) : storage(x.storage),start(x.start),count(x.count) {}
    Int offset(Int i) const {
        if (i.n<0 || i>=count) trap("R_INDEX");
        return start+i;
    }
    T& edit(Int i) requires (Write && !std::same_as<T, bool>) { return storage->at(offset(i).n); }
    T at(Int i) const { return storage->at(offset(i).n); }
    void update(Int i, T v) requires Write { storage->at(offset(i).n)=std::move(v); }
    Option<T> get(Int i) const {
        if (i.n < 0 || i>=count) return None;
        return Some<T>{at(i)};
    }
    bool contains(const T& v) const {
        for(Int i(0); i<count; i+=Int(1)) if (at(i)==v) return true;
        return false;
    }
    struct Iterator {
        const Slice &view;
        Int index;
        bool operator!=(const Iterator& b) const { return index!=b.index; }
        T operator*() const { return view.at(index); }
        void operator++() { index+=Int(1); }
    };
    Iterator begin() const { return {*this,Int(0)}; }
    Iterator end() const { return {*this,count}; }
};
template<class T> Slice<T,true>& read_binding(Slice<T,true>& s) { return s; }
template<class T,bool W> Int bija_length(const Slice<T,W>& s) { return s.count; }
template<class T> auto read_slice(const Vec<T>& items, Int start, Int count) {
    return Slice<T,false>(items.items,start,count);
}
template<class T> auto edit_slice(Vec<T>& items, Int start, Int count) {
    return Slice<T,true>(items.items,start,count);
}
template<class T,class P> auto read_slice(const Vec<T>& items, P p) {
    static_assert(P::template valid<"start","count">());
    return read_slice(items,p.template take<"start">(),p.template take<"count">());
}
template<class T,class P> auto edit_slice(Vec<T>& items, P p) {
    static_assert(P::template valid<"start","count">());
    return edit_slice(items,p.template take<"start">(),p.template take<"count">());
}
