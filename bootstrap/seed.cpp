#include "runtime.hpp"
struct Program {
static auto named_ch(auto p) { static_assert(decltype(p)::template valid<"","s","i">()); return f_ch(p.template first<"s">(), p.template take<"i">()); } static auto f_ch(const String& v_s, const Int& v_i) -> String { CallDepth bija_depth;
{ auto matched = char_at(v_s, v_i);
if (matched.is_Some()) { auto own_c = matched.get_Some(); const auto& v_c = own_c;
return (String("") + text(v_c) + String(""));
} else if (matched.is_None()) {
return (String(""));
} else { trap("incomplete match"); } }
}
static auto named_has(auto p) { static_assert(decltype(p)::template valid<"","chars","c">()); return f_has(p.template first<"chars">(), p.template take<"c">()); } static auto f_has(const String& v_chars, const String& v_c) -> bool { CallDepth bija_depth;
auto own_i = Int{0}; auto& v_i = own_i;
while ((v_i < char_count(v_chars))) {
if ((f_ch(v_chars,v_i) == v_c)) {
return true;
}
v_i += Int{1};
}
return false;
}
static auto named_digit(auto p) { static_assert(decltype(p)::template valid<"","c">()); return f_digit(p.template first<"c">()); } static auto f_digit(const String& v_c) -> bool { CallDepth bija_depth;
return f_has((String("0123456789")),v_c);
}
static auto named_letter(auto p) { static_assert(decltype(p)::template valid<"","c">()); return f_letter(p.template first<"c">()); } static auto f_letter(const String& v_c) -> bool { CallDepth bija_depth;
return f_has((String("_abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ")),v_c);
}
static auto named_identifier(auto p) { static_assert(decltype(p)::template valid<"","word">()); return f_identifier(p.template first<"word">()); } static auto f_identifier(const String& v_word) -> bool { CallDepth bija_depth;
if (((v_word == (String("default"))) || bija_not(f_letter(f_ch(v_word,Int{0}))))) {
return false;
}
auto own_i = Int{1}; auto& v_i = own_i;
while ((v_i < char_count(v_word))) {
auto own_c = f_ch(v_word,v_i); auto& v_c = read_binding(own_c);
if ((bija_not(f_letter(v_c)) && bija_not(f_digit(v_c)))) {
return false;
}
v_i += Int{1};
}
return true;
}
static auto named_emit_marker(auto p) { static_assert(decltype(p)::template valid<"","words","mark">()); return f_emit_marker(p.template first<"words">(), p.template take<"mark">()); } static auto f_emit_marker(Mutable<Vec<String>> p_words, const String& v_mark) -> bool { CallDepth bija_depth; auto& v_words = p_words.ref;
auto own_end = bija_length(v_words); auto& v_end = own_end;
if ((v_end == Int{0})) {
return false;
}
auto own_start = (v_end - Int{1}); auto& v_start = own_start;
if ((v_words.at(v_start) == (String("}")))) {
auto own_level = Int{1}; auto& v_level = own_level;
while (((v_start > Int{0}) && (v_level > Int{0}))) {
v_start -= Int{1};
if ((v_words.at(v_start) == (String("{")))) {
v_level -= Int{1};
}
if ((v_words.at(v_start) == (String("}")))) {
v_level += Int{1};
}
}
if (((v_start == Int{0}) || (v_level != Int{0}))) {
return false;
}
v_start -= Int{1};
}
if (((bija_not(f_identifier(v_words.at(v_start))) || (v_words.at(v_start) == (String("return")))) || (v_words.at(v_start) == (String("match"))))) {
return false;
}
while (((v_start >= Int{2}) && (v_words.at((v_start - Int{1})) == (String("."))))) {
v_start -= Int{2};
}
v_words.push((String("")));
while ((v_end > v_start)) {
auto own_item = text(v_words.at((v_end - Int{1}))); auto& v_item = read_binding(own_item);
v_words.update(v_end, std::move(own_item));
v_end -= Int{1};
}
v_words.update(v_start, text(v_mark));
return true;
}
static auto named_read_suffix(auto p) { static_assert(decltype(p)::template valid<"","s","start","signature">()); return f_read_suffix(p.template first<"s">(), p.template take<"start">(), p.template take<"signature">()); } static auto f_read_suffix(const String& v_s, const Int& v_start, const bool& v_signature) -> bool { CallDepth bija_depth;
auto own_i = v_start; auto& v_i = own_i;
while (((f_ch(v_s,v_i) == (String(" "))) || (f_ch(v_s,v_i) == (String("\t"))))) {
v_i += Int{1};
}
auto own_next = f_ch(v_s,v_i); auto& v_next = read_binding(own_next);
return (f_has((String(".:,)}")),v_next) || (v_signature && (((v_next == (String(""))) || (v_next == (String("f")))) || (v_next == (String("/"))))));
}
static auto named_lex(auto p) { static_assert(decltype(p)::template valid<"","s","start">()); return f_lex(p.template first<"s">(), p.template take<"start">()); } static auto f_lex(const String& v_s, const Int& v_start) -> Vec<String> { CallDepth bija_depth;
Vec<String> own_words = {}; auto& v_words = own_words;
auto own_i = v_start; auto& v_i = own_i;
while ((v_i < char_count(v_s))) {
auto own_c = f_ch(v_s,v_i); auto& v_c = read_binding(own_c);
v_i += Int{1};
if (((v_c == (String(" "))) || (v_c == (String("\t"))))) {
continue;
}
if (((v_c == (String("/"))) && (f_ch(v_s,v_i) == (String("/"))))) {
break;
}
String own_word = text(v_c); auto& v_word = own_word;
if ((v_c == (String("\"")))) {
for (;;) {
auto own_part = f_ch(v_s,v_i); auto& v_part = read_binding(own_part);
if ((v_part == (String("")))) {
v_words.push((String("?")));
return std::move(own_words);
}
v_word = (String("") + text(v_word) + String("") + text(v_part) + String(""));
v_i += Int{1};
if ((v_part == (String("\"")))) {
break;
}
if ((v_part == (String("\\")))) {
auto own_escaped = f_ch(v_s,v_i); auto& v_escaped = read_binding(own_escaped);
v_word = (String("") + text(v_word) + String("") + text(v_escaped) + String(""));
v_i += Int{1};
}
}
v_words.push(std::move(own_word));
continue;
}
if ((f_letter(v_c) || f_digit(v_c))) {
for (;;) {
auto own_part = f_ch(v_s,v_i); auto& v_part = read_binding(own_part);
if ((bija_not(f_letter(v_part)) && bija_not(f_digit(v_part)))) {
break;
}
v_word = (String("") + text(v_word) + String("") + text(v_part) + String(""));
v_i += Int{1};
}
v_words.push(std::move(own_word));
continue;
}
if ((f_has((String("<>*")),v_c) && (f_ch(v_s,v_i) == v_c))) {
v_word = (String("") + text(v_c) + String("") + text(v_c) + String(""));
v_i += Int{1};
}
if ((f_has((String("=!<>+-*/%")),v_c) && (f_ch(v_s,v_i) == (String("="))))) {
v_word = (String("") + text(v_c) + String("="));
v_i += Int{1};
}
if ((((v_word == (String("!"))) || (v_word == (String("#")))) || ((v_word == (String("&"))) && f_read_suffix(v_s,v_i,((bija_length(v_words) > Int{0}) && (v_words.at(Int{0}) == (String("fn")))))))) {
auto own_accepted = f_emit_marker(change(v_words),v_word); auto& v_accepted = read_binding(own_accepted);
if (bija_not(v_accepted)) {
return array_of((String("?")));
}
continue;
}
v_words.push(std::move(own_word));
}
return std::move(own_words);
}
static auto named_interpolation(auto p) { static_assert(decltype(p)::template valid<"","word","i">()); return f_interpolation(p.template first<"word">(), p.template take<"i">()); } static auto f_interpolation(const String& v_word, Mutable<Int> p_i) -> String { CallDepth bija_depth; auto& v_i = p_i.ref;
String own_name = (String("")); auto& v_name = own_name;
while (((v_i < char_count(v_word)) && (f_ch(v_word,v_i) != (String("}"))))) {
auto own_part = f_ch(v_word,v_i); auto& v_part = read_binding(own_part);
v_name = (String("") + text(v_name) + String("") + text(v_part) + String(""));
v_i += Int{1};
}
return std::move(own_name);
}
static auto named_invalid_condition(auto p) { static_assert(decltype(p)::template valid<"","t">()); return f_invalid_condition(p.template first<"t">()); } static auto f_invalid_condition(const Vec<String>& v_t) -> bool { CallDepth bija_depth;
auto own_mutation = bija_contains(v_t, (String("!"))); auto& v_mutation = own_mutation;
auto own_logical = (bija_contains(v_t, (String("and"))) || bija_contains(v_t, (String("or")))); auto& v_logical = own_logical;
for (const auto v_word : snapshot(v_t)) {
if ((f_ch(v_word,Int{0}) != (String("\"")))) {
continue;
}
auto own_i = Int{1}; auto& v_i = own_i;
while ((v_i < (char_count(v_word) - Int{1}))) {
auto own_c = f_ch(v_word,v_i); auto& v_c = read_binding(own_c);
v_i += Int{1};
if ((v_c == (String("\\")))) {
v_i += Int{1};
}
if (((v_c == (String("$"))) && (f_ch(v_word,v_i) == (String("{"))))) {
v_i += Int{1};
auto own_name = f_interpolation(v_word,change(v_i)); auto& v_name = read_binding(own_name);
auto own_parts = f_lex(v_name,Int{0}); auto& v_parts = read_binding(own_parts);
v_mutation = (v_mutation || bija_contains(v_parts, (String("!"))));
v_logical = ((v_logical || bija_contains(v_parts, (String("and")))) || bija_contains(v_parts, (String("or"))));
v_i += Int{1};
}
}
}
return (v_mutation && v_logical);
}
static auto named_literal(auto p) { static_assert(decltype(p)::template valid<"","word">()); return f_literal(p.template first<"word">()); } static auto f_literal(const String& v_word) -> String { CallDepth bija_depth;
String own_code = (String("(String(\"")); auto& v_code = own_code;
auto own_i = Int{1}; auto& v_i = own_i;
while ((v_i < (char_count(v_word) - Int{1}))) {
auto own_c = f_ch(v_word,v_i); auto& v_c = read_binding(own_c);
v_i += Int{1};
if ((v_c == (String("\\")))) {
auto own_esc = f_ch(v_word,v_i); auto& v_esc = read_binding(own_esc);
if (bija_not(f_has((String("nt\\\"r")),v_esc))) {
return (String("INVALID_ESCAPE"));
}
v_code = (String("") + text(v_code) + String("\\") + text(v_esc) + String(""));
v_i += Int{1};
continue;
}
if (((v_c == (String("$"))) && (f_ch(v_word,v_i) == (String("{"))))) {
v_i += Int{1};
auto own_name = f_interpolation(v_word,change(v_i)); auto& v_name = read_binding(own_name);
if ((f_ch(v_word,v_i) != (String("}")))) {
return (String("INVALID_INTERPOLATION"));
}
v_i += Int{1};
auto own_parts = f_lex(v_name,Int{0}); auto& v_parts = read_binding(own_parts);
auto own_value = f_expr(v_parts,Int{0},bija_length(v_parts)); auto& v_value = read_binding(own_value);
v_code = (String("") + text(v_code) + String("\") + text(") + text(v_value) + String(") + String(\""));
continue;
}
v_code = (String("") + text(v_code) + String("") + text(v_c) + String(""));
}
return (String("") + text(v_code) + String("\"))"));
}
static auto named_comma(auto p) { static_assert(decltype(p)::template valid<"","t","a","b">()); return f_comma(p.template first<"t">(), p.template take<"a">(), p.template take<"b">()); } static auto f_comma(const Vec<String>& v_t, const Int& v_a, const Int& v_b) -> Int { CallDepth bija_depth;
auto own_depth = Int{0}; auto& v_depth = own_depth;
auto own_i = v_a; auto& v_i = own_i;
while ((v_i < v_b)) {
if ((((v_t.at(v_i) == (String("("))) || (v_t.at(v_i) == (String("[")))) || (v_t.at(v_i) == (String("{"))))) {
v_depth += Int{1};
}
if ((((v_t.at(v_i) == (String(")"))) || (v_t.at(v_i) == (String("]")))) || (v_t.at(v_i) == (String("}"))))) {
v_depth -= Int{1};
}
if (((v_t.at(v_i) == (String(","))) && (v_depth == Int{0}))) {
return v_i;
}
v_i += Int{1};
}
return v_b;
}
static auto named_ty(auto p) { static_assert(decltype(p)::template valid<"","t","a","b">()); return f_ty(p.template first<"t">(), p.template take<"a">(), p.template take<"b">()); } static auto f_ty(const Vec<String>& v_t, const Int& v_a, const Int& v_b) -> String { CallDepth bija_depth;
if (((((v_b == (v_a + Int{3})) && (v_t.at((v_a + Int{1})) == (String(".")))) && f_identifier(v_t.at(v_a))) && f_identifier(v_t.at((v_a + Int{2}))))) {
String own_module = text(v_t.at(v_a)); auto& v_module = read_binding(own_module);
String own_name = text(v_t.at((v_a + Int{2}))); auto& v_name = read_binding(own_name);
return (String("M_") + text(v_module) + String("::T_") + text(v_name) + String(""));
}
if ((((v_b >= (v_a + Int{5})) && (v_t.at(v_a) == (String("(")))) && (v_t.at((v_b - Int{1})) == (String(")"))))) {
auto own_split = f_comma(v_t,(v_a + Int{1}),(v_b - Int{1})); auto& v_split = read_binding(own_split);
if ((v_split < (v_b - Int{1}))) {
auto own_left = f_ty(v_t,(v_a + Int{1}),v_split); auto& v_left = read_binding(own_left);
auto own_right = f_ty(v_t,(v_split + Int{1}),(v_b - Int{1})); auto& v_right = read_binding(own_right);
return (String("std::pair<") + text(v_left) + String(", ") + text(v_right) + String(">"));
}
}
if ((v_b == (v_a + Int{1}))) {
if ((v_t.at(v_a) == (String("Byte")))) {
return (String("U8"));
}
if (((v_t.at(v_a) == (String("UInt"))) || (v_t.at(v_a) == (String("Size"))))) {
return (String("U64"));
}
String own_width = text(v_t.at(v_a)); auto& v_width = read_binding(own_width);
if ((((((((v_width == (String("U8"))) || (v_width == (String("U16")))) || (v_width == (String("U32")))) || (v_width == (String("U64")))) || (v_width == (String("I8")))) || (v_width == (String("I16")))) || (v_width == (String("I32"))))) {
return std::move(own_width);
}
if (((v_t.at(v_a) == (String("Int"))) || (v_t.at(v_a) == (String("I64"))))) {
return (String("Int"));
}
if ((v_t.at(v_a) == (String("String")))) {
return (String("String"));
}
if ((v_t.at(v_a) == (String("Bool")))) {
return (String("bool"));
}
}
if (((v_b == (v_a + Int{1})) && f_identifier(v_t.at(v_a)))) {
String own_name = text(v_t.at(v_a)); auto& v_name = read_binding(own_name);
return (String("T_") + text(v_name) + String(""));
}
if ((((v_b >= (v_a + Int{4})) && (v_t.at((v_a + Int{1})) == (String("{")))) && (v_t.at((v_b - Int{1})) == (String("}"))))) {
if ((((v_t.at(v_a) == (String("Array"))) && (v_b == (v_a + Int{6}))) && (v_t.at((v_a + Int{3})) == (String(","))))) {
auto own_element = f_ty(v_t,(v_a + Int{2}),(v_a + Int{3})); auto& v_element = read_binding(own_element);
String own_length = text(v_t.at((v_a + Int{4}))); auto& v_length = read_binding(own_length);
auto own_i = Int{0}; auto& v_i = own_i;
while ((v_i < char_count(v_length))) {
if (bija_not(f_digit(f_ch(v_length,v_i)))) {
return (String("INVALID_LENGTH"));
}
v_i += Int{1};
}
return (String("Fixed<") + text(v_element) + String(", ") + text(v_length) + String(">"));
}
if ((v_t.at(v_a) == (String("Set")))) {
auto own_key = f_ty(v_t,(v_a + Int{2}),(v_b - Int{1})); auto& v_key = read_binding(own_key);
return (String("Set<") + text(v_key) + String(">"));
}
if ((v_t.at(v_a) == (String("Map")))) {
auto own_split = f_comma(v_t,(v_a + Int{2}),(v_b - Int{1})); auto& v_split = read_binding(own_split);
if ((v_split >= (v_b - Int{1}))) {
return (String("INVALID_MAP"));
}
auto own_key = f_ty(v_t,(v_a + Int{2}),v_split); auto& v_key = read_binding(own_key);
auto own_value = f_ty(v_t,(v_split + Int{1}),(v_b - Int{1})); auto& v_value = read_binding(own_value);
return (String("Map<") + text(v_key) + String(", ") + text(v_value) + String(">"));
}
if (((v_t.at(v_a) == (String("Option"))) || (v_t.at(v_a) == (String("List"))))) {
auto own_inner = f_ty(v_t,(v_a + Int{2}),(v_b - Int{1})); auto& v_inner = read_binding(own_inner);
if ((v_t.at(v_a) == (String("List")))) {
return (String("Vec<") + text(v_inner) + String(">"));
}
return (String("Option<") + text(v_inner) + String(">"));
}
if ((v_t.at(v_a) == (String("Result")))) {
auto own_depth = Int{0}; auto& v_depth = own_depth;
auto own_i = (v_a + Int{2}); auto& v_i = own_i;
while ((v_i < (v_b - Int{1}))) {
if ((v_t.at(v_i) == (String("{")))) {
v_depth += Int{1};
}
if ((v_t.at(v_i) == (String("}")))) {
v_depth -= Int{1};
}
if (((v_t.at(v_i) == (String(","))) && (v_depth == Int{0}))) {
auto own_ok = f_ty(v_t,(v_a + Int{2}),v_i); auto& v_ok = read_binding(own_ok);
auto own_err = f_ty(v_t,(v_i + Int{1}),(v_b - Int{1})); auto& v_err = read_binding(own_err);
return (String("Result<") + text(v_ok) + String(", ") + text(v_err) + String(">"));
}
v_i += Int{1};
}
}
if ((f_identifier(v_t.at(v_a)) && (v_t.at(v_a) != (String("Result"))))) {
String own_name = text(v_t.at(v_a)); auto& v_name = read_binding(own_name);
auto own_inner = f_ty(v_t,(v_a + Int{2}),(v_b - Int{1})); auto& v_inner = read_binding(own_inner);
return (String("T_") + text(v_name) + String("<") + text(v_inner) + String(">"));
}
}
return (String("INVALID_TYPE"));
}
static auto named_precedence(auto p) { static_assert(decltype(p)::template valid<"","op">()); return f_precedence(p.template first<"op">()); } static auto f_precedence(const String& v_op) -> Int { CallDepth bija_depth;
if ((v_op == (String("or")))) {
return Int{1};
}
if ((v_op == (String("and")))) {
return Int{2};
}
if (((((((v_op == (String("=="))) || (v_op == (String("!=")))) || (v_op == (String("<")))) || (v_op == (String(">")))) || (v_op == (String("<=")))) || (v_op == (String(">="))))) {
return Int{3};
}
if ((v_op == (String("|")))) {
return Int{4};
}
if ((v_op == (String("^")))) {
return Int{5};
}
if ((v_op == (String("&")))) {
return Int{6};
}
if (((v_op == (String("<<"))) || (v_op == (String(">>"))))) {
return Int{7};
}
if (((v_op == (String("+"))) || (v_op == (String("-"))))) {
return Int{8};
}
if ((((v_op == (String("*"))) || (v_op == (String("/")))) || (v_op == (String("%"))))) {
return Int{9};
}
if ((v_op == (String("**")))) {
return Int{10};
}
if ((v_op == (String("as")))) {
return Int{11};
}
return Int{0};
}
static auto named_argument(auto p) { static_assert(decltype(p)::template valid<"","t","a","b">()); return f_argument(p.template first<"t">(), p.template take<"a">(), p.template take<"b">()); } static auto f_argument(const Vec<String>& v_t, const Int& v_a, const Int& v_b) -> String { CallDepth bija_depth;
if ((((v_b > (v_a + Int{2})) && (v_t.at((v_a + Int{1})) == (String("=")))) && f_identifier(v_t.at(v_a)))) {
String own_name = text(v_t.at(v_a)); auto& v_name = read_binding(own_name);
auto own_value = f_expr(v_t,(v_a + Int{2}),v_b); auto& v_value = read_binding(own_value);
return (String(".v_") + text(v_name) + String(" = ") + text(v_value) + String(""));
}
return f_expr(v_t,v_a,v_b);
}
static auto named_arguments(auto p) { static_assert(decltype(p)::template valid<"","t","a","b">()); return f_arguments(p.template first<"t">(), p.template take<"a">(), p.template take<"b">()); } static auto f_arguments(const Vec<String>& v_t, const Int& v_a, const Int& v_b) -> String { CallDepth bija_depth;
auto own_i = v_a; auto& v_i = own_i;
while (((v_i + Int{1}) < v_b)) {
if (((v_t.at(v_i) == (String("!"))) && f_identifier(v_t.at((v_i + Int{1}))))) {
auto own_j = v_a; auto& v_j = own_j;
while ((v_j < v_b)) {
if (((v_j != (v_i + Int{1})) && (v_t.at(v_j) == v_t.at((v_i + Int{1}))))) {
return (String("CONFLICTING_ARGUMENTS"));
}
v_j += Int{1};
}
}
v_i += Int{1};
}
String own_out = (String("")); auto& v_out = own_out;
auto own_start = v_a; auto& v_start = own_start;
while ((v_start < v_b)) {
auto own_stop = f_comma(v_t,v_start,v_b); auto& v_stop = read_binding(own_stop);
auto own_value = f_argument(v_t,v_start,v_stop); auto& v_value = read_binding(own_value);
if ((v_start > v_a)) {
v_out = (String("") + text(v_out) + String(","));
}
v_out = (String("") + text(v_out) + String("") + text(v_value) + String(""));
v_start = (v_stop + Int{1});
}
return std::move(own_out);
}
static auto named_named_fields(auto p) { static_assert(decltype(p)::template valid<"","t","a","b">()); return f_named_fields(p.template first<"t">(), p.template take<"a">(), p.template take<"b">()); } static auto f_named_fields(const Vec<String>& v_t, const Int& v_a, const Int& v_b) -> String { CallDepth bija_depth;
String own_output = (String("")); auto& v_output = own_output;
auto own_i = v_a; auto& v_i = own_i;
while ((v_i < v_b)) {
auto own_stop = f_comma(v_t,v_i,v_b); auto& v_stop = read_binding(own_stop);
if ((((v_stop <= (v_i + Int{2})) || (v_t.at((v_i + Int{1})) != (String("=")))) || bija_not(f_identifier(v_t.at(v_i))))) {
return (String("MIXED_ARGUMENTS"));
}
String own_key = text(v_t.at(v_i)); auto& v_key = read_binding(own_key);
auto own_value = f_expr(v_t,(v_i + Int{2}),v_stop); auto& v_value = read_binding(own_value);
v_output = (String("") + text(v_output) + String("field<\"") + text(v_key) + String("\">(") + text(v_value) + String("),"));
v_i = (v_stop + Int{1});
}
return std::move(own_output);
}
static auto named_pipeline(auto p) { static_assert(decltype(p)::template valid<"","t","a","bar","b">()); return f_pipeline(p.template first<"t">(), p.template take<"a">(), p.template take<"bar">(), p.template take<"b">()); } static auto f_pipeline(const Vec<String>& v_t, const Int& v_a, const Int& v_bar, const Int& v_b) -> String { CallDepth bija_depth;
if ((((v_bar + Int{2}) >= v_b) || bija_not(f_identifier(v_t.at((v_bar + Int{2})))))) {
return (String("INVALID_PIPE"));
}
auto own_input = f_expr(v_t,v_a,v_bar); auto& v_input = read_binding(own_input);
String own_name = text(v_t.at((v_bar + Int{2}))); auto& v_name = read_binding(own_name);
if ((v_b == (v_bar + Int{3}))) {
return (String("f_") + text(v_name) + String("(") + text(v_input) + String(")"));
}
if ((((v_b <= (v_bar + Int{5})) || (v_t.at((v_bar + Int{3})) != (String("(")))) || (v_t.at((v_b - Int{1})) != (String(")"))))) {
return (String("INVALID_PIPE"));
}
if ((v_t.at((v_bar + Int{5})) == (String("=")))) {
auto own_fields = f_named_fields(v_t,(v_bar + Int{4}),(v_b - Int{1})); auto& v_fields = read_binding(own_fields);
return (String("named_") + text(v_name) + String("(Pack{std::tuple{field<\"\">(") + text(v_input) + String("),") + text(v_fields) + String("}})"));
}
auto own_args = f_arguments(v_t,(v_bar + Int{4}),(v_b - Int{1})); auto& v_args = read_binding(own_args);
return (String("f_") + text(v_name) + String("(") + text(v_input) + String(",") + text(v_args) + String(")"));
}
static auto named_atom(auto p) { static_assert(decltype(p)::template valid<"","word">()); return f_atom(p.template first<"word">()); } static auto f_atom(const String& v_word) -> String { CallDepth bija_depth;
if ((f_ch(v_word,Int{0}) == (String("\"")))) {
return f_literal(v_word);
}
if ((v_word == (String("self")))) {
return (String("(*this)"));
}
if ((((v_word == (String("true"))) || (v_word == (String("false")))) || (v_word == (String("None"))))) {
return text(v_word);
}
if (f_identifier(v_word)) {
return (String("v_") + text(v_word) + String(""));
}
auto own_i = Int{0}; auto& v_i = own_i;
while ((v_i < char_count(v_word))) {
if (bija_not(f_digit(f_ch(v_word,v_i)))) {
return (String("INVALID_ATOM"));
}
v_i += Int{1};
}
auto own_start = Int{0}; auto& v_start = own_start;
while ((((v_start + Int{1}) < char_count(v_word)) && (f_ch(v_word,v_start) == (String("0"))))) {
v_start += Int{1};
}
String own_decimal = (String("")); auto& v_decimal = own_decimal;
while ((v_start < char_count(v_word))) {
auto own_c = f_ch(v_word,v_start); auto& v_c = read_binding(own_c);
v_decimal = (String("") + text(v_decimal) + String("") + text(v_c) + String(""));
v_start += Int{1};
}
return (String("Int{") + text(v_decimal) + String("}"));
}
static auto named_choice_expr(auto p) { static_assert(decltype(p)::template valid<"","t","a","b">()); return f_choice_expr(p.template first<"t">(), p.template take<"a">(), p.template take<"b">()); } static auto f_choice_expr(const Vec<String>& v_t, const Int& v_a, const Int& v_b) -> String { CallDepth bija_depth;
auto own_level = Int{0}; auto& v_level = own_level;
auto own_question = v_a; auto& v_question = own_question;
auto own_colon = v_a; auto& v_colon = own_colon;
auto own_count = Int{0}; auto& v_count = own_count;
auto own_i = v_a; auto& v_i = own_i;
while ((v_i < v_b)) {
auto own_token = text(v_t.at(v_i)); auto& v_token = read_binding(own_token);
if (((v_token == (String("("))) || (v_token == (String("["))))) {
v_level += Int{1};
}
if (((v_token == (String(")"))) || (v_token == (String("]"))))) {
v_level -= Int{1};
}
if ((v_token == (String("?")))) {
v_count += Int{1};
if ((v_level == Int{0})) {
v_question = v_i;
}
}
if (((v_level == Int{0}) && (v_token == (String(":"))))) {
v_colon = v_i;
}
v_i += Int{1};
}
if ((v_question == v_a)) {
return (String(""));
}
if ((((v_count != Int{1}) || (v_colon <= (v_question + Int{1}))) || ((v_colon + Int{1}) >= v_b))) {
return (String("E_TERNARY"));
}
Vec<String> own_test = {}; auto& v_test = own_test;
auto own_j = v_a; auto& v_j = own_j;
while ((v_j < v_question)) {
v_test.push(text(v_t.at(v_j)));
v_j += Int{1};
}
if (f_invalid_condition(v_test)) {
return (String("E_CONDITION"));
}
auto own_check = f_expr(v_t,v_a,v_question); auto& v_check = read_binding(own_check);
auto own_yes = f_expr(v_t,(v_question + Int{1}),v_colon); auto& v_yes = read_binding(own_yes);
auto own_no = f_expr(v_t,(v_colon + Int{1}),v_b); auto& v_no = read_binding(own_no);
return (String("(bija_condition(") + text(v_check) + String(") ? (") + text(v_yes) + String(") : (") + text(v_no) + String("))"));
}
static auto named_expr(auto p) { static_assert(decltype(p)::template valid<"","t","a","b">()); return f_expr(p.template first<"t">(), p.template take<"a">(), p.template take<"b">()); } static auto f_expr(const Vec<String>& v_t, const Int& v_a, const Int& v_b) -> String { CallDepth bija_depth;
if ((v_a >= v_b)) {
return (String("MISSING_EXPRESSION"));
}
String own_first = text(v_t.at(v_a)); auto& v_first = read_binding(own_first);
if ((v_b == (v_a + Int{1}))) {
return f_atom(v_first);
}
if (bija_contains(v_t, (String("?")))) {
auto own_choice = f_choice_expr(v_t,v_a,v_b); auto& v_choice = read_binding(own_choice);
if ((v_choice != (String("")))) {
return std::move(own_choice);
}
}
auto own_depth = Int{0}; auto& v_depth = own_depth;
auto own_bar = v_a; auto& v_bar = own_bar;
auto own_cut = v_a; auto& v_cut = own_cut;
auto own_best = Int{12}; auto& v_best = own_best;
auto own_open = v_a; auto& v_open = own_open;
auto own_i = v_a; auto& v_i = own_i;
while ((v_i < v_b)) {
String own_token = text(v_t.at(v_i)); auto& v_token = read_binding(own_token);
if (((v_token == (String("("))) || (v_token == (String("["))))) {
if ((v_depth == Int{0})) {
v_open = v_i;
}
v_depth += Int{1};
}
if (((v_token == (String(")"))) || (v_token == (String("]"))))) {
v_depth -= Int{1};
if ((v_depth < Int{0})) {
return (String("UNBALANCED"));
}
}
if (((v_depth == Int{0}) && (v_i > v_a))) {
if ((((v_token == (String("|"))) && ((v_i + Int{1}) < v_b)) && (v_t.at((v_i + Int{1})) == (String(">"))))) {
v_bar = v_i;
}
auto own_rank = f_precedence(v_token); auto& v_rank = own_rank;
if (((v_token == (String("-"))) && (f_precedence(v_t.at((v_i - Int{1}))) > Int{0}))) {
v_rank = Int{0};
}
if ((((v_rank == Int{1}) && (v_best == Int{2})) || ((v_rank == Int{2}) && (v_best == Int{1})))) {
return (String("MIXED_LOGIC"));
}
if (((v_rank > Int{0}) && (v_rank <= v_best))) {
if (((v_token == (String("**"))) && (((v_first == (String("-"))) || (v_best == Int{10})) || (((v_i + Int{1}) < v_b) && (v_t.at((v_i + Int{1})) == (String("-"))))))) {
return (String("AMBIGUOUS_POWER"));
}
v_best = v_rank;
v_cut = v_i;
}
}
v_i += Int{1};
}
if ((v_depth != Int{0})) {
return (String("UNBALANCED"));
}
if ((v_bar > v_a)) {
return f_pipeline(v_t,v_a,v_bar,v_b);
}
if ((v_cut > v_a)) {
String own_op = text(v_t.at(v_cut)); auto& v_op = own_op;
if ((v_op == (String("and")))) {
v_op = (String("&&"));
}
if ((v_op == (String("or")))) {
v_op = (String("||"));
}
auto own_left = f_expr(v_t,v_a,v_cut); auto& v_left = read_binding(own_left);
if ((v_op == (String("as")))) {
auto own_kind = f_ty(v_t,(v_cut + Int{1}),v_b); auto& v_kind = read_binding(own_kind);
return (String("convert<") + text(v_kind) + String(">(") + text(v_left) + String(")"));
}
auto own_right = f_expr(v_t,(v_cut + Int{1}),v_b); auto& v_right = read_binding(own_right);
if ((v_op == (String("**")))) {
return (String("power(") + text(v_left) + String(", ") + text(v_right) + String(")"));
}
return (String("(") + text(v_left) + String(" ") + text(v_op) + String(" ") + text(v_right) + String(")"));
}
if ((v_first == (String("try")))) {
auto own_value = f_expr(v_t,(v_a + Int{1}),v_b); auto& v_value = read_binding(own_value);
return (String("({ auto checked = ") + text(v_value) + String("; if (checked.is_Err()) return Err{checked.get_Err()}; checked.get_Ok(); })"));
}
if ((v_first == (String("~")))) {
auto own_operand = f_expr(v_t,(v_a + Int{1}),v_b); auto& v_operand = read_binding(own_operand);
return (String("(~") + text(v_operand) + String(")"));
}
if (((v_first == (String("not"))) || (v_first == (String("-"))))) {
auto own_inner = f_expr(v_t,(v_a + Int{1}),v_b); auto& v_inner = read_binding(own_inner);
if ((v_first == (String("not")))) {
return (String("bija_not(") + text(v_inner) + String(")"));
}
if (((v_b == (v_a + Int{2})) && (v_inner == (String("Int{9223372036854775808}"))))) {
return (String("Int{std::numeric_limits<std::int64_t>::min()}"));
}
return (String("(-") + text(v_inner) + String(")"));
}
if ((((((v_b == (v_a + Int{4})) && (v_first == (String("!")))) && (v_t.at((v_a + Int{1})) == (String("self")))) && (v_t.at((v_a + Int{2})) == (String(".")))) && f_identifier(v_t.at((v_a + Int{3}))))) {
String own_target = text(v_t.at((v_a + Int{3}))); auto& v_target = read_binding(own_target);
return (String("change(this->v_") + text(v_target) + String(")"));
}
if ((((v_first == (String("!"))) && (v_b == (v_a + Int{2}))) && f_identifier(v_t.at((v_a + Int{1}))))) {
String own_target = text(v_t.at((v_a + Int{1}))); auto& v_target = read_binding(own_target);
return (String("change(v_") + text(v_target) + String(")"));
}
if (((v_first == (String("#"))) && (v_b == (v_a + Int{2})))) {
String own_name = text(v_t.at((v_a + Int{1}))); auto& v_name = read_binding(own_name);
if (f_identifier(v_name)) {
return (String("std::move(own_") + text(v_name) + String(")"));
}
}
if ((((v_first == (String("["))) && (v_open == v_a)) && (v_t.at((v_b - Int{1})) == (String("]"))))) {
auto own_values = f_arguments(v_t,(v_a + Int{1}),(v_b - Int{1})); auto& v_values = read_binding(own_values);
if ((v_values == (String("")))) {
return (String("{}"));
}
return (String("array_of(") + text(v_values) + String(")"));
}
if ((((v_t.at((v_b - Int{1})) == (String("]"))) && (v_open > v_a)) && (v_t.at(v_open) == (String("["))))) {
auto own_items = f_expr(v_t,v_a,v_open); auto& v_items = read_binding(own_items);
auto own_index = f_expr(v_t,(v_open + Int{1}),(v_b - Int{1})); auto& v_index = read_binding(own_index);
return (String("") + text(v_items) + String(".at(") + text(v_index) + String(")"));
}
auto own_owner = v_a; auto& v_owner = own_owner;
if ((((v_b >= (v_a + Int{5})) && (v_t.at((v_a + Int{1})) == (String(".")))) && (v_t.at((v_a + Int{3})) == (String("."))))) {
v_owner += Int{2};
}
if (((((v_b >= (v_owner + Int{3})) && (v_t.at((v_owner + Int{1})) == (String(".")))) && f_has((String("ABCDEFGHIJKLMNOPQRSTUVWXYZ")),f_ch(v_t.at(v_owner),Int{0}))) && f_identifier(v_t.at((v_owner + Int{2}))))) {
auto own_kind = f_ty(v_t,v_a,(v_owner + Int{1})); auto& v_kind = read_binding(own_kind);
String own_tag = text(v_t.at((v_owner + Int{2}))); auto& v_tag = read_binding(own_tag);
if ((v_b == (v_owner + Int{3}))) {
return (String("") + text(v_kind) + String("::make_") + text(v_tag) + String("()"));
}
if (((v_open == (v_owner + Int{3})) && (v_t.at((v_b - Int{1})) == (String(")"))))) {
if ((((v_open + Int{2}) < v_b) && (v_t.at((v_open + Int{2})) == (String("="))))) {
auto own_fields = f_named_fields(v_t,(v_open + Int{1}),(v_b - Int{1})); auto& v_fields = read_binding(own_fields);
return (String("") + text(v_kind) + String("::named_") + text(v_tag) + String("(Pack{std::tuple{") + text(v_fields) + String("}})"));
}
auto own_payload = f_arguments(v_t,(v_open + Int{1}),(v_b - Int{1})); auto& v_payload = read_binding(own_payload);
return (String("") + text(v_kind) + String("::make_") + text(v_tag) + String("(") + text(v_payload) + String(")"));
}
}
if ((((v_b >= (v_a + Int{3})) && (v_t.at((v_b - Int{2})) == (String(".")))) && f_identifier(v_t.at((v_b - Int{1}))))) {
auto own_base = f_expr(v_t,v_a,(v_b - Int{2})); auto& v_base = read_binding(own_base);
String own_field = text(v_t.at((v_b - Int{1}))); auto& v_field = read_binding(own_field);
return (String("") + text(v_base) + String(".v_") + text(v_field) + String(""));
}
if (((v_t.at((v_b - Int{1})) != (String(")"))) || (v_t.at(v_open) != (String("("))))) {
return (String("INVALID_EXPRESSION"));
}
if ((v_open == v_a)) {
if ((f_comma(v_t,(v_a + Int{1}),(v_b - Int{1})) < (v_b - Int{1}))) {
auto own_pair = f_arguments(v_t,(v_a + Int{1}),(v_b - Int{1})); auto& v_pair = read_binding(own_pair);
return (String("std::pair{") + text(v_pair) + String("}"));
}
return f_expr(v_t,(v_a + Int{1}),(v_b - Int{1}));
}
auto own_args = f_arguments(v_t,(v_open + Int{1}),(v_b - Int{1})); auto& v_args = read_binding(own_args);
if (((((v_open >= (v_a + Int{4})) && f_identifier(v_first)) && (v_t.at((v_a + Int{1})) == (String("{")))) && (v_t.at((v_open - Int{1})) == (String("}"))))) {
auto own_item = f_ty(v_t,(v_a + Int{2}),(v_open - Int{1})); auto& v_item = read_binding(own_item);
if (f_has((String("ABCDEFGHIJKLMNOPQRSTUVWXYZ")),f_ch(v_first,Int{0}))) {
return (String("(T_") + text(v_first) + String("<") + text(v_item) + String("> { ") + text(v_args) + String(" })"));
}
if ((((v_open + Int{2}) < v_b) && (v_t.at((v_open + Int{2})) == (String("="))))) {
auto own_fields = f_named_fields(v_t,(v_open + Int{1}),(v_b - Int{1})); auto& v_fields = read_binding(own_fields);
return (String("named_") + text(v_first) + String("<") + text(v_item) + String(">(Pack{std::tuple{") + text(v_fields) + String("}})"));
}
return (String("f_") + text(v_first) + String("<") + text(v_item) + String(">(") + text(v_args) + String(")"));
}
if (((v_open == (v_a + Int{1})) && f_identifier(v_first))) {
if ((((v_first == (String("Ok"))) || (v_first == (String("Err")))) || (v_first == (String("Some"))))) {
return (String("") + text(v_first) + String("{") + text(v_args) + String("}"));
}
if ((v_first == (String("String")))) {
return (String("text(") + text(v_args) + String(")"));
}
if (f_has((String("ABCDEFGHIJKLMNOPQRSTUVWXYZ")),f_ch(v_first,Int{0}))) {
auto own_fields = f_named_fields(v_t,(v_open + Int{1}),(v_b - Int{1})); auto& v_fields = read_binding(own_fields);
return (String("make_") + text(v_first) + String("(Pack{std::tuple{") + text(v_fields) + String("}})"));
}
if ((((v_open + Int{2}) < v_b) && (v_t.at((v_open + Int{2})) == (String("="))))) {
auto own_fields = f_named_fields(v_t,(v_open + Int{1}),(v_b - Int{1})); auto& v_fields = read_binding(own_fields);
return (String("named_") + text(v_first) + String("(Pack{std::tuple{") + text(v_fields) + String("}})"));
}
return (String("f_") + text(v_first) + String("(") + text(v_args) + String(")"));
}
if (((v_open >= (v_a + Int{3})) && (v_t.at((v_open - Int{2})) == (String("."))))) {
String own_method = text(v_t.at((v_open - Int{1}))); auto& v_method = read_binding(own_method);
if (bija_not(f_identifier(v_method))) {
return (String("INVALID_METHOD"));
}
if ((((((v_first == (String("!"))) && (v_open == (v_a + Int{4}))) && f_identifier(v_t.at((v_a + Int{1})))) && (v_method == (String("pop")))) && (v_args == (String(""))))) {
String own_name = text(v_t.at((v_a + Int{1}))); auto& v_name = read_binding(own_name);
return (String("v_") + text(v_name) + String(".pop()"));
}
if ((((v_open == (v_a + Int{3})) && f_identifier(v_first)) && f_has((String("ABCDEFGHIJKLMNOPQRSTUVWXYZ")),f_ch(v_method,Int{0})))) {
auto own_fields = f_named_fields(v_t,(v_open + Int{1}),(v_b - Int{1})); auto& v_fields = read_binding(own_fields);
return (String("v_") + text(v_first) + String(".make_") + text(v_method) + String("(Pack{std::tuple{") + text(v_fields) + String("}})"));
}
if ((((v_method == (String("slice"))) && (v_open == (v_a + Int{4}))) && f_identifier(v_t.at((v_a + Int{1}))))) {
String own_function = (String("read_slice")); auto& v_function = own_function;
if ((v_first == (String("!")))) {
v_function = (String("edit_slice"));
}
if (((v_first != (String("!"))) && (v_first != (String("&"))))) {
return (String("MISSING_SLICE_MARKER"));
}
String own_name = text(v_t.at((v_a + Int{1}))); auto& v_name = read_binding(own_name);
if ((((v_open + Int{2}) < v_b) && (v_t.at((v_open + Int{2})) == (String("="))))) {
auto own_fields = f_named_fields(v_t,(v_open + Int{1}),(v_b - Int{1})); auto& v_fields = read_binding(own_fields);
return (String("") + text(v_function) + String("(v_") + text(v_name) + String(", Pack{std::tuple{") + text(v_fields) + String("}})"));
}
return (String("") + text(v_function) + String("(v_") + text(v_name) + String(", ") + text(v_args) + String(")"));
}
if ((v_method == (String("drop")))) {
return (String("INVALID_DROP"));
}
if ((((v_first == (String("!"))) && (v_open > (v_a + Int{4}))) && f_identifier(v_t.at((v_a + Int{1}))))) {
auto own_part = (v_a + Int{2}); auto& v_part = own_part;
while ((v_part < (v_open - Int{2}))) {
if (((v_t.at(v_part) != (String("."))) || bija_not(f_identifier(v_t.at((v_part + Int{1})))))) {
return (String("INVALID_MUTABLE_RECEIVER"));
}
v_part += Int{2};
}
auto own_projected = f_expr(v_t,(v_a + Int{1}),(v_open - Int{2})); auto& v_projected = read_binding(own_projected);
if ((((v_open + Int{2}) < v_b) && (v_t.at((v_open + Int{2})) == (String("="))))) {
auto own_fields = f_named_fields(v_t,(v_open + Int{1}),(v_b - Int{1})); auto& v_fields = read_binding(own_fields);
return (String("") + text(v_projected) + String(".named_mut_") + text(v_method) + String("(Pack{std::tuple{") + text(v_fields) + String("}})"));
}
return (String("") + text(v_projected) + String(".mut_") + text(v_method) + String("(") + text(v_args) + String(")"));
}
if (((((v_first == (String("!"))) || (v_first == (String("#")))) && (v_open == (v_a + Int{4}))) && f_identifier(v_t.at((v_a + Int{1}))))) {
String own_receiver = text(v_t.at((v_a + Int{1}))); auto& v_receiver = read_binding(own_receiver);
if ((v_first == (String("#")))) {
if ((((v_open + Int{2}) < v_b) && (v_t.at((v_open + Int{2})) == (String("="))))) {
auto own_fields = f_named_fields(v_t,(v_open + Int{1}),(v_b - Int{1})); auto& v_fields = read_binding(own_fields);
return (String("std::move(own_") + text(v_receiver) + String(").named_take_") + text(v_method) + String("(Pack{std::tuple{") + text(v_fields) + String("}})"));
}
return (String("std::move(own_") + text(v_receiver) + String(").take_") + text(v_method) + String("(") + text(v_args) + String(")"));
}
if ((((v_open + Int{2}) < v_b) && (v_t.at((v_open + Int{2})) == (String("="))))) {
auto own_fields = f_named_fields(v_t,(v_open + Int{1}),(v_b - Int{1})); auto& v_fields = read_binding(own_fields);
return (String("v_") + text(v_receiver) + String(".named_mut_") + text(v_method) + String("(Pack{std::tuple{") + text(v_fields) + String("}})"));
}
return (String("v_") + text(v_receiver) + String(".mut_") + text(v_method) + String("(") + text(v_args) + String(")"));
}
auto own_recv = f_expr(v_t,v_a,(v_open - Int{2})); auto& v_recv = read_binding(own_recv);
if ((((v_open + Int{2}) < v_b) && (v_t.at((v_open + Int{2})) == (String("="))))) {
auto own_fields = f_named_fields(v_t,(v_open + Int{1}),(v_b - Int{1})); auto& v_fields = read_binding(own_fields);
return (String("") + text(v_recv) + String(".named_") + text(v_method) + String("(Pack{std::tuple{") + text(v_fields) + String("}})"));
}
if ((v_method == (String("contains")))) {
return (String("bija_contains(") + text(v_recv) + String(", ") + text(v_args) + String(")"));
}
if ((v_method == (String("get")))) {
return (String("") + text(v_recv) + String(".get(") + text(v_args) + String(")"));
}
if (((v_method == (String("length"))) && (v_args == (String(""))))) {
return (String("bija_length(") + text(v_recv) + String(")"));
}
if (((v_method == (String("trim"))) && (v_args == (String(""))))) {
return (String("bija_trim(") + text(v_recv) + String(")"));
}
if (((v_method == (String("split"))) || (v_method == (String("at"))))) {
return (String("bija_") + text(v_method) + String("(") + text(v_recv) + String(", ") + text(v_args) + String(")"));
}
if (((v_method == (String("byte_count"))) && (v_args == (String(""))))) {
return (String("byte_count(") + text(v_recv) + String(")"));
}
if ((v_method == (String("byte_at")))) {
return (String("byte_at(") + text(v_recv) + String(", ") + text(v_args) + String(")"));
}
if (((v_method == (String("char_count"))) && (v_args == (String(""))))) {
return (String("char_count(") + text(v_recv) + String(")"));
}
if ((v_method == (String("char_at")))) {
return (String("char_at(") + text(v_recv) + String(", ") + text(v_args) + String(")"));
}
return (String("") + text(v_recv) + String(".f_") + text(v_method) + String("(") + text(v_args) + String(")"));
}
return (String("INVALID_CALL"));
}
static auto named_type_prefix(auto p) { static_assert(decltype(p)::template valid<"","t","end">()); return f_type_prefix(p.template first<"t">(), p.template take<"end">()); } static auto f_type_prefix(const Vec<String>& v_t, const Int& v_end) -> String { CallDepth bija_depth;
if ((v_end == Int{2})) {
return (String(""));
}
if (((((v_end < Int{5}) || (v_t.at(Int{2}) != (String("{")))) || bija_not(f_identifier(v_t.at(Int{3})))) || (v_t.at((v_end - Int{1})) != (String("}"))))) {
return (String("INVALID_GENERIC"));
}
String own_name = text(v_t.at(Int{3})); auto& v_name = read_binding(own_name);
if ((v_end == Int{5})) {
return (String("template<class T_") + text(v_name) + String("> "));
}
if (((v_end == Int{6}) && (v_t.at(Int{4}) == (String("Equatable"))))) {
return (String("template<Equatable T_") + text(v_name) + String("> "));
}
if (((v_end == Int{6}) && (v_t.at(Int{4}) == (String("Integer"))))) {
return (String("template<Integer T_") + text(v_name) + String("> "));
}
if (((v_end == Int{6}) && f_identifier(v_t.at(Int{4})))) {
String own_constraint = text(v_t.at(Int{4})); auto& v_constraint = read_binding(own_constraint);
return (String("template<class T_") + text(v_name) + String("> requires (is_") + text(v_constraint) + String("<T_") + text(v_name) + String(">) "));
}
return (String("INVALID_CONSTRAINT"));
}
static auto named_requirement(auto p) { static_assert(decltype(p)::template valid<"","t","n">()); return f_requirement(p.template first<"t">(), p.template take<"n">()); } static auto f_requirement(const Vec<String>& v_t, const Int& v_n) -> String { CallDepth bija_depth;
if ((((v_n < Int{5}) || (v_t.at(Int{0}) != (String("fn")))) || bija_not(f_identifier(v_t.at(Int{1}))))) {
return (String("INVALID_REQUIREMENT"));
}
String own_name = text(v_t.at(Int{1})); auto& v_name = read_binding(own_name);
auto own_i = Int{2}; auto& v_i = own_i;
String own_guard = (String("")); auto& v_guard = own_guard;
if ((v_t.at(v_i) == (String("named")))) {
v_guard = (String("E_NAMED{}"));
v_i += Int{1};
}
if ((v_t.at(v_i) != (String("(")))) {
return (String("INVALID_REQUIREMENT"));
}
v_i += Int{1};
String own_receiver = (String("std::as_const(obj).f_")); auto& v_receiver = own_receiver;
if ((v_t.at(v_i) == (String("!")))) {
v_receiver = (String("obj.mut_"));
v_i += Int{1};
}
if (((v_i >= v_n) || (v_t.at(v_i) != (String("self"))))) {
return (String("MISSING_SELF"));
}
v_i += Int{1};
String own_args = text(v_guard); auto& v_args = own_args;
while (((v_i < v_n) && (v_t.at(v_i) == (String(","))))) {
v_i += Int{2};
auto own_start = v_i; auto& v_start = read_binding(own_start);
while ((((v_i < v_n) && (v_t.at(v_i) != (String(",")))) && (v_t.at(v_i) != (String(")"))))) {
v_i += Int{1};
}
auto own_kind = f_ty(v_t,v_start,v_i); auto& v_kind = read_binding(own_kind);
if ((v_args != (String("")))) {
v_args = (String("") + text(v_args) + String(","));
}
v_args = (String("") + text(v_args) + String("std::declval<const ") + text(v_kind) + String("&>()"));
}
if (((v_i >= v_n) || (v_t.at(v_i) != (String(")"))))) {
return (String("INVALID_REQUIREMENT"));
}
String own_result = (String("void")); auto& v_result = own_result;
if (((v_i + Int{1}) < v_n)) {
v_result = f_ty(v_t,(v_i + Int{1}),v_n);
}
return (String("{ ") + text(v_receiver) + String("") + text(v_name) + String("(") + text(v_args) + String(") } -> std::same_as<") + text(v_result) + String(">;"));
}
static auto named_signature(auto p) { static_assert(decltype(p)::template valid<"","t","n">()); return f_signature(p.template first<"t">(), p.template take<"n">()); } static auto f_signature(const Vec<String>& v_t, const Int& v_n) -> String { CallDepth bija_depth;
if (((v_n < Int{5}) || bija_not(f_identifier(v_t.at(Int{1}))))) {
return (String("INVALID_FUNCTION"));
}
String own_name = text(v_t.at(Int{1})); auto& v_name = own_name;
auto own_open = Int{2}; auto& v_open = own_open;
while (((v_open < v_n) && (v_t.at(v_open) != (String("("))))) {
v_open += Int{1};
}
if ((v_open >= (v_n - Int{2}))) {
return (String("INVALID_FUNCTION"));
}
auto own_only = ((v_open > Int{2}) && (v_t.at((v_open - Int{1})) == (String("named")))); auto& v_only = read_binding(own_only);
auto own_end = v_open; auto& v_end = own_end;
if (v_only) {
v_end -= Int{1};
}
auto own_prefix = f_type_prefix(v_t,v_end); auto& v_prefix = read_binding(own_prefix);
String own_code = (String("") + text(v_prefix) + String("static auto f_") + text(v_name) + String("(")); auto& v_code = own_code;
String own_separator = (String("")); auto& v_separator = own_separator;
String own_qualifier = (String("")); auto& v_qualifier = own_qualifier;
String own_call_prefix = (String("f_")); auto& v_call_prefix = own_call_prefix;
String own_setup = (String(" CallDepth bija_depth;")); auto& v_setup = own_setup;
String own_keys = (String("\"\"")); auto& v_keys = own_keys;
String own_unpack = (String("")); auto& v_unpack = own_unpack;
auto own_named = ((v_end == Int{2}) || v_only); auto& v_named = own_named;
String own_storage = (String("static ")); auto& v_storage = own_storage;
auto own_i = (v_open + Int{1}); auto& v_i = own_i;
if (((((v_i + Int{1}) < v_n) && ((v_t.at(v_i) == (String("!"))) || (v_t.at(v_i) == (String("#"))))) && (v_t.at((v_i + Int{1})) == (String("self"))))) {
if ((v_t.at(v_i) == (String("!")))) {
v_name = (String("mut_") + text(v_name) + String(""));
}
if ((v_t.at(v_i) == (String("#")))) {
v_name = (String("take_") + text(v_name) + String(""));
v_qualifier = (String(" &&"));
v_named = v_only;
}
v_storage = (String(""));
v_call_prefix = (String(""));
v_code = (String("") + text(v_prefix) + String("auto ") + text(v_name) + String("("));
v_i += Int{2};
if ((v_t.at(v_i) == (String(",")))) {
v_i += Int{1};
}
}
if ((v_t.at(v_i) == (String("self")))) {
v_code = (String("") + text(v_prefix) + String("auto f_") + text(v_name) + String("("));
v_storage = (String(""));
v_qualifier = (String(" const"));
v_i += Int{1};
if ((v_t.at(v_i) == (String(",")))) {
v_i += Int{1};
}
}
if (v_only) {
v_keys = (String(""));
}
while (((v_i < (v_n - Int{1})) && (v_t.at(v_i) != (String(")"))))) {
String own_arg = text(v_t.at(v_i)); auto& v_arg = read_binding(own_arg);
if (bija_not(f_identifier(v_arg))) {
return (String("INVALID_PARAMETER"));
}
v_i += Int{1};
auto own_start = v_i; auto& v_start = read_binding(own_start);
auto own_depth = Int{0}; auto& v_depth = own_depth;
while (((v_i < (v_n - Int{1})) && (v_t.at(v_i) != (String(")"))))) {
if (((v_t.at(v_i) == (String(","))) && (v_depth == Int{0}))) {
break;
}
if ((v_t.at(v_i) == (String("{")))) {
v_depth += Int{1};
}
if ((v_t.at(v_i) == (String("}")))) {
v_depth -= Int{1};
}
v_i += Int{1};
}
if ((v_start == v_i)) {
return (String("MISSING_TYPE"));
}
auto own_stop = v_i; auto& v_stop = read_binding(own_stop);
v_i = v_start;
while (((v_i < v_stop) && (v_t.at(v_i) != (String("="))))) {
v_i += Int{1};
}
String own_fallback = (String("")); auto& v_fallback = own_fallback;
if ((v_i < v_stop)) {
v_fallback = f_expr(v_t,(v_i + Int{1}),v_stop);
}
if ((v_only && (v_separator == (String(""))))) {
v_code = (String("") + text(v_code) + String("E_NAMED"));
if ((v_fallback != (String("")))) {
v_code = (String("") + text(v_code) + String(" = {}"));
}
v_code = (String("") + text(v_code) + String(", "));
v_unpack = (String("E_NAMED{}, "));
}
auto own_offset = v_start; auto& v_offset = own_offset;
String own_mode = (String("const ")); auto& v_mode = own_mode;
String own_reference = (String("&")); auto& v_reference = own_reference;
if ((v_t.at(v_start) == (String("#")))) {
v_offset += Int{1};
v_mode = (String(""));
v_reference = (String(""));
v_setup = (String("") + text(v_setup) + String(" auto& own_") + text(v_arg) + String(" = v_") + text(v_arg) + String(";"));
}
auto own_slice_type = (((((v_start + Int{5}) == v_i) && (v_t.at((v_start + Int{1})) == (String("Slice")))) && (v_t.at((v_start + Int{2})) == (String("{")))) && (v_t.at((v_start + Int{4})) == (String("}")))); auto& v_slice_type = read_binding(own_slice_type);
if ((v_slice_type && ((v_t.at(v_start) == (String("!"))) || (v_t.at(v_start) == (String("&")))))) {
auto own_item = f_ty(v_t,(v_start + Int{3}),(v_start + Int{4})); auto& v_item = read_binding(own_item);
if ((v_t.at(v_start) == (String("!")))) {
v_code = (String("") + text(v_code) + String("") + text(v_separator) + String("Mutable<Slice<") + text(v_item) + String(",true>> p_") + text(v_arg) + String(""));
v_setup = (String("") + text(v_setup) + String(" auto& v_") + text(v_arg) + String(" = p_") + text(v_arg) + String(".ref;"));
}
if ((v_t.at(v_start) == (String("&")))) {
v_code = (String("") + text(v_code) + String("") + text(v_separator) + String("const Slice<") + text(v_item) + String(",false>& v_") + text(v_arg) + String(""));
}
}
if (((v_t.at(v_start) == (String("!"))) && bija_not(v_slice_type))) {
auto own_target = f_ty(v_t,(v_start + Int{1}),v_i); auto& v_target = read_binding(own_target);
v_code = (String("") + text(v_code) + String("") + text(v_separator) + String("Mutable<") + text(v_target) + String("> p_") + text(v_arg) + String(""));
v_setup = (String("") + text(v_setup) + String(" auto& v_") + text(v_arg) + String(" = p_") + text(v_arg) + String(".ref;"));
}
if (((v_t.at(v_start) != (String("!"))) && bija_not(v_slice_type))) {
auto own_kind = f_ty(v_t,v_offset,v_i); auto& v_kind = read_binding(own_kind);
v_code = (String("") + text(v_code) + String("") + text(v_separator) + String("") + text(v_mode) + String("") + text(v_kind) + String("") + text(v_reference) + String(" v_") + text(v_arg) + String(""));
}
if ((v_i < v_stop)) {
v_code = (String("") + text(v_code) + String(" = ") + text(v_fallback) + String(""));
}
String own_getter = (String("take")); auto& v_getter = own_getter;
if ((v_separator == (String("")))) {
v_getter = (String("first"));
}
v_unpack = (String("") + text(v_unpack) + String("") + text(v_separator) + String("p.template ") + text(v_getter) + String("<\"") + text(v_arg) + String("\">(") + text(v_fallback) + String(")"));
if ((v_keys != (String("")))) {
v_keys = (String("") + text(v_keys) + String(","));
}
v_keys = (String("") + text(v_keys) + String("\"") + text(v_arg) + String("\""));
v_i = v_stop;
v_separator = (String(", "));
if (((v_i < (v_n - Int{1})) && (v_t.at(v_i) == (String(","))))) {
v_i += Int{1};
}
}
if ((v_i >= (v_n - Int{1}))) {
return (String("MISSING_PAREN"));
}
if ((v_named && (v_unpack != (String(""))))) {
if ((v_qualifier == (String(" &&")))) {
v_call_prefix = (String("std::move(*this)."));
}
auto own_wrapper = (String("") + text(v_storage) + String("auto named_") + text(v_name) + String("(auto p)") + text(v_qualifier) + String(" { static_assert(decltype(p)::template valid<") + text(v_keys) + String(">()); return ") + text(v_call_prefix) + String("") + text(v_name) + String("")); auto& v_wrapper = read_binding(own_wrapper);
if ((v_end > Int{2})) {
String own_item = text(v_t.at(Int{3})); auto& v_item = read_binding(own_item);
v_code = (String("") + text(v_prefix) + String("") + text(v_wrapper) + String("<T_") + text(v_item) + String(">(") + text(v_unpack) + String("); } ") + text(v_code) + String(""));
}
v_code = (String("") + text(v_wrapper) + String("(") + text(v_unpack) + String("); } ") + text(v_code) + String(""));
}
if ((v_i == (v_n - Int{2}))) {
return (String("") + text(v_code) + String(")") + text(v_qualifier) + String(" -> void {") + text(v_setup) + String(""));
}
if ((((((v_i + Int{7}) == v_n) && (v_t.at((v_i + Int{2})) == (String("Slice")))) && (v_t.at((v_i + Int{3})) == (String("{")))) && (v_t.at((v_i + Int{5})) == (String("}"))))) {
auto own_item = f_ty(v_t,(v_i + Int{4}),(v_i + Int{5})); auto& v_item = read_binding(own_item);
auto own_write = (v_t.at((v_i + Int{1})) == (String("!"))); auto& v_write = read_binding(own_write);
return (String("") + text(v_code) + String(")") + text(v_qualifier) + String(" -> Slice<") + text(v_item) + String(",") + text(v_write) + String("> {") + text(v_setup) + String(""));
}
if ((((v_i + Int{2}) < v_n) && (v_t.at((v_i + Int{1})) == (String("!"))))) {
if (((v_t.at((v_open + Int{1})) != (String("!"))) || (v_t.at((v_open + Int{2})) != (String("self"))))) {
return (String("INVALID_MUTABLE_SOURCE"));
}
auto own_inner = f_ty(v_t,(v_i + Int{2}),(v_n - Int{1})); auto& v_inner = read_binding(own_inner);
return (String("") + text(v_code) + String(") -> Mutable<") + text(v_inner) + String("> {") + text(v_setup) + String(""));
}
if ((((v_i + Int{2}) < v_n) && (v_t.at((v_i + Int{1})) == (String("&"))))) {
auto own_inner = f_ty(v_t,(v_i + Int{2}),(v_n - Int{1})); auto& v_inner = read_binding(own_inner);
return (String("") + text(v_code) + String(")") + text(v_qualifier) + String(" -> ") + text(v_inner) + String(" {") + text(v_setup) + String(""));
}
auto own_result = f_ty(v_t,(v_i + Int{1}),(v_n - Int{1})); auto& v_result = read_binding(own_result);
return (String("") + text(v_code) + String(")") + text(v_qualifier) + String(" -> ") + text(v_result) + String(" {") + text(v_setup) + String(""));
}
static auto named_collection(auto p) { static_assert(decltype(p)::template valid<"","t","a","b","mapping">()); return f_collection(p.template first<"t">(), p.template take<"a">(), p.template take<"b">(), p.template take<"mapping">()); } static auto f_collection(const Vec<String>& v_t, const Int& v_a, const Int& v_b, const bool& v_mapping) -> String { CallDepth bija_depth;
auto own_i = v_a; auto& v_i = own_i;
String own_items = (String("")); auto& v_items = own_items;
while ((v_i < v_b)) {
auto own_stop = f_comma(v_t,v_i,v_b); auto& v_stop = read_binding(own_stop);
if (v_mapping) {
auto own_eq = v_i; auto& v_eq = own_eq;
while (((v_eq < v_stop) && (v_t.at(v_eq) != (String("="))))) {
v_eq += Int{1};
}
if ((v_eq >= v_stop)) {
return (String("MISSING_KEY"));
}
auto own_key = f_expr(v_t,v_i,v_eq); auto& v_key = read_binding(own_key);
auto own_value = f_expr(v_t,(v_eq + Int{1}),v_stop); auto& v_value = read_binding(own_value);
v_items = (String("") + text(v_items) + String("{") + text(v_key) + String(", ") + text(v_value) + String("},"));
}
if (bija_not(v_mapping)) {
auto own_item = f_expr(v_t,v_i,v_stop); auto& v_item = read_binding(own_item);
v_items = (String("") + text(v_items) + String("") + text(v_item) + String(","));
}
v_i = (v_stop + Int{1});
}
return (String("{") + text(v_items) + String("}"));
}
static auto named_statement(auto p) { static_assert(decltype(p)::template valid<"","t","n","line">()); return f_statement(p.template first<"t">(), p.template take<"n">(), p.template take<"line">()); } static auto f_statement(const Vec<String>& v_t, const Int& v_n, const Int& v_line) -> String { CallDepth bija_depth;
String own_head = text(v_t.at(Int{0})); auto& v_head = read_binding(own_head);
if ((v_head == (String("defer")))) {
if ((((v_n < Int{4}) || bija_contains(v_t, (String("try")))) || (v_t.at((v_n - Int{1})) != (String(")"))))) {
return (String("INVALID_DEFER"));
}
auto own_action = f_expr(v_t,Int{1},v_n); auto& v_action = read_binding(own_action);
return (String("Cleanup cleanup_") + text(v_line) + String("{[&]() -> void { return ") + text(v_action) + String("; }};"));
}
if (((((((v_head == (String("let"))) && (v_n >= Int{8})) && (v_t.at(Int{1}) == (String("(")))) && (v_t.at(Int{3}) == (String(",")))) && (v_t.at(Int{5}) == (String(")")))) && (v_t.at(Int{6}) == (String("="))))) {
if ((bija_not(f_identifier(v_t.at(Int{2}))) || bija_not(f_identifier(v_t.at(Int{4}))))) {
return (String("INVALID_PAIR"));
}
String own_left = text(v_t.at(Int{2})); auto& v_left = read_binding(own_left);
String own_right = text(v_t.at(Int{4})); auto& v_right = read_binding(own_right);
auto own_value = f_expr(v_t,Int{7},v_n); auto& v_value = read_binding(own_value);
return (String("const auto [v_") + text(v_left) + String(", v_") + text(v_right) + String("] = ") + text(v_value) + String(";"));
}
if (((v_head == (String("let"))) || (v_head == (String("var"))))) {
if (((v_n < Int{3}) || bija_not(f_identifier(v_t.at(Int{1}))))) {
return (String("INVALID_BINDING"));
}
String own_name = text(v_t.at(Int{1})); auto& v_name = read_binding(own_name);
auto own_i = Int{2}; auto& v_i = own_i;
while (((v_i < v_n) && (v_t.at(v_i) != (String("="))))) {
v_i += Int{1};
}
String own_code = (String("auto own_") + text(v_name) + String("")); auto& v_code = own_code;
if ((v_i > Int{2})) {
auto own_kind = f_ty(v_t,Int{2},v_i); auto& v_kind = read_binding(own_kind);
v_code = (String("") + text(v_kind) + String(" own_") + text(v_name) + String(""));
if (((v_i == v_n) && (v_head == (String("let"))))) {
return (String("") + text(v_kind) + String(" own_") + text(v_name) + String("; auto& v_") + text(v_name) + String(" = own_") + text(v_name) + String(";"));
}
}
if (((v_i == v_n) && (v_head == (String("let"))))) {
return (String("") + text(v_code) + String(";"));
}
String own_init; auto& v_init = own_init;

if ((((((((v_t.at(Int{2}) == (String("Map"))) || (v_t.at(Int{2}) == (String("Set")))) || (v_t.at(Int{2}) == (String("Array")))) || (v_t.at(Int{2}) == (String("List")))) && ((v_i + Int{2}) < v_n)) && (v_t.at((v_i + Int{1})) == (String("[")))) && (v_t.at((v_n - Int{1})) == (String("]"))))) {
v_init = f_collection(v_t,(v_i + Int{2}),(v_n - Int{1}),(v_t.at(Int{2}) == (String("Map"))));
} else {
v_init = f_expr(v_t,(v_i + Int{1}),v_n);
}
if ((v_head == (String("var")))) {
return (String("") + text(v_code) + String(" = ") + text(v_init) + String("; auto& v_") + text(v_name) + String(" = own_") + text(v_name) + String(";"));
}
return (String("") + text(v_code) + String(" = ") + text(v_init) + String("; auto& v_") + text(v_name) + String(" = read_binding(own_") + text(v_name) + String(");"));
}
if ((v_head == (String("return")))) {
if ((v_n == Int{1})) {
return (String("return;"));
}
auto own_result = f_expr(v_t,Int{1},v_n); auto& v_result = read_binding(own_result);
return (String("return ") + text(v_result) + String(";"));
}
if (((v_n == Int{1}) && ((v_head == (String("break"))) || (v_head == (String("continue")))))) {
return (String("") + text(v_head) + String(";"));
}
if ((((v_n > Int{5}) && f_identifier(v_head)) && (v_t.at(Int{1}) == (String("["))))) {
auto own_end = Int{2}; auto& v_end = own_end;
auto own_depth = Int{1}; auto& v_depth = own_depth;
while ((v_end < v_n)) {
if ((v_t.at(v_end) == (String("[")))) {
v_depth += Int{1};
}
if ((v_t.at(v_end) == (String("]")))) {
v_depth -= Int{1};
if ((v_depth == Int{0})) {
break;
}
}
v_end += Int{1};
}
auto own_cursor = (v_end + Int{1}); auto& v_cursor = own_cursor;
String own_path = (String("")); auto& v_path = own_path;
while (((((v_cursor + Int{1}) < v_n) && (v_t.at(v_cursor) == (String(".")))) && f_identifier(v_t.at((v_cursor + Int{1}))))) {
String own_field = text(v_t.at((v_cursor + Int{1}))); auto& v_field = read_binding(own_field);
v_path = (String("") + text(v_path) + String(".v_") + text(v_field) + String(""));
v_cursor += Int{2};
}
if ((((v_path != (String(""))) && ((v_cursor + Int{1}) < v_n)) && (v_t.at(v_cursor) == (String("="))))) {
auto own_key = f_expr(v_t,Int{2},v_end); auto& v_key = read_binding(own_key);
auto own_value = f_expr(v_t,(v_cursor + Int{1}),v_n); auto& v_value = read_binding(own_value);
return (String("{ auto bija_index = ") + text(v_key) + String("; v_") + text(v_head) + String(".edit(bija_index)") + text(v_path) + String(" = ") + text(v_value) + String("; }"));
}
if ((((v_end + Int{2}) < v_n) && (v_t.at((v_end + Int{1})) == (String("="))))) {
auto own_key = f_expr(v_t,Int{2},v_end); auto& v_key = read_binding(own_key);
auto own_value = f_expr(v_t,(v_end + Int{2}),v_n); auto& v_value = read_binding(own_value);
return (String("v_") + text(v_head) + String(".update(") + text(v_key) + String(", ") + text(v_value) + String(");"));
}
}
if (((((v_n > Int{4}) && f_identifier(v_head)) && (v_t.at(Int{1}) == (String(".")))) && f_identifier(v_t.at(Int{2})))) {
String own_op = text(v_t.at(Int{3})); auto& v_op = read_binding(own_op);
if (((((((v_op == (String("="))) || (v_op == (String("+=")))) || (v_op == (String("-=")))) || (v_op == (String("*=")))) || (v_op == (String("/=")))) || (v_op == (String("%="))))) {
auto own_target = f_expr(v_t,Int{0},Int{3}); auto& v_target = read_binding(own_target);
auto own_value = f_expr(v_t,Int{4},v_n); auto& v_value = read_binding(own_value);
return (String("") + text(v_target) + String(" ") + text(v_op) + String(" ") + text(v_value) + String(";"));
}
}
if (((v_n > Int{2}) && f_identifier(v_head))) {
String own_op = text(v_t.at(Int{1})); auto& v_op = read_binding(own_op);
if ((((v_op == (String("="))) || (v_op == (String("+=")))) || (v_op == (String("-="))))) {
auto own_value = f_expr(v_t,Int{2},v_n); auto& v_value = read_binding(own_value);
return (String("v_") + text(v_head) + String(" ") + text(v_op) + String(" ") + text(v_value) + String(";"));
}
}
if (((((((v_head == (String("!"))) && (v_n >= Int{6})) && f_identifier(v_t.at(Int{1}))) && (v_t.at(Int{2}) == (String(".")))) && (v_t.at(Int{4}) == (String("(")))) && (v_t.at((v_n - Int{1})) == (String(")"))))) {
String own_name = text(v_t.at(Int{1})); auto& v_name = read_binding(own_name);
if ((v_t.at(Int{3}) == (String("append")))) {
auto own_value = f_expr(v_t,Int{5},(v_n - Int{1})); auto& v_value = read_binding(own_value);
return (String("v_") + text(v_name) + String(".push(") + text(v_value) + String(");"));
}
if (((v_t.at(Int{3}) == (String("pop"))) && (v_n == Int{6}))) {
return (String("v_") + text(v_name) + String(".pop();"));
}
}
auto own_code = f_expr(v_t,Int{0},v_n); auto& v_code = read_binding(own_code);
return (String("") + text(v_code) + String(";"));
}
static auto named_missing_arm(auto p) { static_assert(decltype(p)::template valid<"","tag">()); return f_missing_arm(p.template first<"tag">()); } static auto f_missing_arm(const String& v_tag) -> String { CallDepth bija_depth;
if ((v_tag == (String("Some")))) {
return (String("None"));
}
if ((v_tag == (String("None")))) {
return (String("Some"));
}
if ((v_tag == (String("Err")))) {
return (String("Ok"));
}
if ((v_tag == (String("Ok")))) {
return (String("Err"));
}
return (String(""));
}
static auto named_pattern(auto p) { static_assert(decltype(p)::template valid<"","t","n">()); return f_pattern(p.template first<"t">(), p.template take<"n">()); } static auto f_pattern(const Vec<String>& v_t, const Int& v_n) -> String { CallDepth bija_depth;
String own_tag = text(v_t.at(Int{0})); auto& v_tag = read_binding(own_tag);
if (((v_n == Int{2}) && (v_tag == (String("None"))))) {
return (String("if (matched.is_None()) {"));
}
if (((((v_n == Int{5}) && (v_t.at(Int{1}) == (String("(")))) && (v_t.at(Int{3}) == (String(")")))) && f_identifier(v_t.at(Int{2})))) {
if ((((v_tag == (String("Some"))) || (v_tag == (String("Ok")))) || (v_tag == (String("Err"))))) {
String own_name = text(v_t.at(Int{2})); auto& v_name = read_binding(own_name);
return (String("if (matched.is_") + text(v_tag) + String("()) { auto own_") + text(v_name) + String(" = matched.get_") + text(v_tag) + String("(); const auto& v_") + text(v_name) + String(" = own_") + text(v_name) + String(";"));
}
}
return (String("INVALID_PATTERN"));
}
static auto named_iteration(auto p) { static_assert(decltype(p)::template valid<"","t","n">()); return f_iteration(p.template first<"t">(), p.template take<"n">()); } static auto f_iteration(const Vec<String>& v_t, const Int& v_n) -> String { CallDepth bija_depth;
String own_name = text(v_t.at(Int{1})); auto& v_name = read_binding(own_name);
if (bija_not(f_identifier(v_name))) {
return (String("INVALID_ITERATOR"));
}
auto own_dot = Int{4}; auto& v_dot = own_dot;
if ((v_t.at(Int{3}) == (String("-")))) {
v_dot += Int{1};
}
if (((((v_dot + Int{3}) < v_n) && (v_t.at(v_dot) == (String(".")))) && (v_t.at((v_dot + Int{1})) == (String("."))))) {
auto own_last = (v_dot + Int{2}); auto& v_last = own_last;
if ((v_t.at(v_last) == (String("-")))) {
v_last += Int{1};
}
if ((((v_last != (v_n - Int{2})) || bija_not(f_digit(f_ch(v_t.at((v_dot - Int{1})),Int{0})))) || bija_not(f_digit(f_ch(v_t.at(v_last),Int{0}))))) {
return (String("INVALID_RANGE"));
}
auto own_low = f_expr(v_t,Int{3},v_dot); auto& v_low = read_binding(own_low);
auto own_high = f_expr(v_t,(v_dot + Int{2}),(v_n - Int{1})); auto& v_high = read_binding(own_high);
return (String("for (const auto v_") + text(v_name) + String(" : bija_range(") + text(v_low) + String(", ") + text(v_high) + String(")) {"));
}
auto own_values = f_expr(v_t,Int{3},(v_n - Int{1})); auto& v_values = read_binding(own_values);
return (String("for (const auto v_") + text(v_name) + String(" : snapshot(") + text(v_values) + String(")) {"));
}
static auto named_variant(auto p) { static_assert(decltype(p)::template valid<"","t","n","record">()); return f_variant(p.template first<"t">(), p.template take<"n">(), p.template take<"record">()); } static auto f_variant(const Vec<String>& v_t, const Int& v_n, const String& v_record) -> String { CallDepth bija_depth;
String own_tag = text(v_t.at(Int{0})); auto& v_tag = read_binding(own_tag);
if ((v_n == Int{1})) {
return (String("static T_") + text(v_record) + String(" make_") + text(v_tag) + String("() { T_") + text(v_record) + String(" x{}; x.tag = Tag::k_") + text(v_tag) + String("; return x; }"));
}
if (((((v_n < Int{5}) || (v_t.at(Int{1}) != (String("(")))) || bija_not(f_identifier(v_t.at(Int{2})))) || (v_t.at((v_n - Int{1})) != (String(")"))))) {
return (String("INVALID_VARIANT"));
}
String own_name = text(v_t.at(Int{2})); auto& v_name = read_binding(own_name);
auto own_kind = f_ty(v_t,Int{3},(v_n - Int{1})); auto& v_kind = read_binding(own_kind);
auto own_data = (String("std::optional<") + text(v_kind) + String("> data_") + text(v_tag) + String(";")); auto& v_data = read_binding(own_data);
auto own_make = (String("static T_") + text(v_record) + String(" make_") + text(v_tag) + String("(") + text(v_kind) + String(" v) { T_") + text(v_record) + String(" x{}; x.tag = Tag::k_") + text(v_tag) + String("; x.data_") + text(v_tag) + String(" = std::move(v); return x; }")); auto& v_make = read_binding(own_make);
auto own_named = (String("template<class P> static T_") + text(v_record) + String(" named_") + text(v_tag) + String("(P p) { static_assert(P::template valid<\"") + text(v_name) + String("\">()); return make_") + text(v_tag) + String("(p.template take<\"") + text(v_name) + String("\">()); }")); auto& v_named = read_binding(own_named);
return (String("") + text(v_data) + String(" ") + text(v_make) + String(" ") + text(v_named) + String(""));
}
static auto named_variant_case(auto p) { static_assert(decltype(p)::template valid<"","t","n">()); return f_variant_case(p.template first<"t">(), p.template take<"n">()); } static auto f_variant_case(const Vec<String>& v_t, const Int& v_n) -> String { CallDepth bija_depth;
if (f_digit(f_ch(v_t.at(Int{0}),Int{0}))) {
auto own_low = f_atom(v_t.at(Int{0})); auto& v_low = read_binding(own_low);
if ((v_n == Int{2})) {
return (String("case ") + text(v_low) + String(".n: {"));
}
if (((((v_n == Int{5}) && (v_t.at(Int{1}) == (String(".")))) && (v_t.at(Int{2}) == (String(".")))) && f_digit(f_ch(v_t.at(Int{3}),Int{0})))) {
auto own_high = f_atom(v_t.at(Int{3})); auto& v_high = read_binding(own_high);
return (String("case ") + text(v_low) + String(".n ... ") + text(v_high) + String(".n: {"));
}
return (String("INVALID_RANGE"));
}
auto own_i = Int{2}; auto& v_i = own_i;
if (((v_n >= Int{6}) && (v_t.at(Int{3}) == (String("."))))) {
v_i = Int{4};
}
if ((((v_n <= v_i) || (v_t.at((v_i - Int{1})) != (String(".")))) || bija_not(f_identifier(v_t.at(v_i))))) {
return (String("INVALID_PATTERN"));
}
auto own_kind = f_ty(v_t,Int{0},(v_i - Int{1})); auto& v_kind = read_binding(own_kind);
String own_tag = text(v_t.at(v_i)); auto& v_tag = read_binding(own_tag);
auto own_label = (String("case ") + text(v_kind) + String("::Tag::k_") + text(v_tag) + String(": {")); auto& v_label = read_binding(own_label);
if ((v_n == (v_i + Int{2}))) {
return (String("") + text(v_label) + String(" static_assert(requires { ") + text(v_kind) + String("::make_") + text(v_tag) + String("(); });"));
}
if (((((v_n == (v_i + Int{5})) && (v_t.at((v_i + Int{1})) == (String("(")))) && f_identifier(v_t.at((v_i + Int{2})))) && (v_t.at((v_i + Int{3})) == (String(")"))))) {
String own_arg = text(v_t.at((v_i + Int{2}))); auto& v_arg = read_binding(own_arg);
return (String("") + text(v_label) + String(" auto own_") + text(v_arg) + String(" = matched.data_") + text(v_tag) + String(".value(); const auto& v_") + text(v_arg) + String(" = own_") + text(v_arg) + String(";"));
}
return (String("INVALID_PATTERN"));
}
static auto f_prelude() -> void { CallDepth bija_depth;
f_print((String("#include \"runtime.hpp\"")));
f_print((String("struct Program {")));
}
static auto f_finish() -> void { CallDepth bija_depth;
f_print((String("};")));
f_print((String("int main(int argc, char **argv) { try { bija_args(argc,argv); Program{}.f_main(); }")));
f_print((String("catch (const std::exception& e) { std::cerr << e.what() << '\\n'; return 1; } }")));
}
static auto named_indent_of(auto p) { static_assert(decltype(p)::template valid<"","s">()); return f_indent_of(p.template first<"s">()); } static auto f_indent_of(const String& v_s) -> Int { CallDepth bija_depth;
auto own_i = Int{0}; auto& v_i = own_i;
while ((f_ch(v_s,v_i) == (String("\t")))) {
v_i += Int{1};
}
return v_i;
}
static auto f_source_lines() -> Result<Vec<String>, String> { CallDepth bija_depth;
Vec<String> own_lines = {}; auto& v_lines = own_lines;
for (;;) {
auto own_row = ({ auto checked = f_read_line(); if (checked.is_Err()) return Err{checked.get_Err()}; checked.get_Ok(); }); auto& v_row = read_binding(own_row);
{ auto matched = std::move(own_row);
if (matched.is_Some()) { auto own_data = matched.get_Some(); const auto& v_data = own_data;
v_lines.push(std::move(own_data));
} else if (matched.is_None()) {
return Ok{std::move(own_lines)};
} else { trap("incomplete match"); } }
}
}
static auto named_balance(auto p) { static_assert(decltype(p)::template valid<"","tokens">()); return f_balance(p.template first<"tokens">()); } static auto f_balance(const Vec<String>& v_tokens) -> Int { CallDepth bija_depth;
auto own_count = Int{0}; auto& v_count = own_count;
for (const auto v_item : snapshot(v_tokens)) {
if (((v_item == (String("("))) || (v_item == (String("["))))) {
v_count += Int{1};
}
if (((v_item == (String(")"))) || (v_item == (String("]"))))) {
v_count -= Int{1};
}
}
return v_count;
}
static auto named_uses(auto p) { static_assert(decltype(p)::template valid<"","t","name">()); return f_uses(p.template first<"t">(), p.template take<"name">()); } static auto f_uses(const Vec<String>& v_t, const String& v_name) -> bool { CallDepth bija_depth;
auto own_i = Int{0}; auto& v_i = own_i;
while ((v_i < bija_length(v_t))) {
if (((v_t.at(v_i) == v_name) && ((v_i == Int{0}) || (v_t.at((v_i - Int{1})) != (String(".")))))) {
if ((((v_i == Int{0}) || ((v_i + Int{1}) == bija_length(v_t))) || (v_t.at((v_i + Int{1})) != (String("="))))) {
return true;
}
}
v_i += Int{1};
}
return false;
}
static auto named_after_move(auto p) { static_assert(decltype(p)::template valid<"","lines","line","depth","name">()); return f_after_move(p.template first<"lines">(), p.template take<"line">(), p.template take<"depth">(), p.template take<"name">()); } static auto f_after_move(const Vec<String>& v_lines, const Int& v_line, const Int& v_depth, const String& v_name) -> Int { CallDepth bija_depth;
auto own_i = v_line; auto& v_i = own_i;
while ((v_i < bija_length(v_lines))) {
auto own_level = f_indent_of(v_lines.at(v_i)); auto& v_level = read_binding(own_level);
auto own_tokens = f_lex(v_lines.at(v_i),v_level); auto& v_tokens = read_binding(own_tokens);
v_i += Int{1};
if ((bija_length(v_tokens) == Int{0})) {
continue;
}
if (((v_tokens.at(Int{0}) == (String("fn"))) || (v_tokens.at(Int{0}) == (String("pub"))))) {
break;
}
if (((((bija_length(v_tokens) >= Int{2}) && (v_tokens.at(Int{0}) == v_name)) && (v_tokens.at(Int{1}) == (String("=")))) && (v_level <= v_depth))) {
auto own_j = Int{2}; auto& v_j = own_j;
while ((v_j < bija_length(v_tokens))) {
if ((v_tokens.at(v_j) == v_name)) {
return v_i;
}
v_j += Int{1};
}
break;
}
if (f_uses(v_tokens,v_name)) {
return v_i;
}
if (((v_level == v_depth) && (((v_tokens.at(Int{0}) == (String("return"))) || (v_tokens.at(Int{0}) == (String("continue")))) || (v_tokens.at(Int{0}) == (String("break")))))) {
break;
}
}
return Int{0};
}
static auto named_writes(auto p) { static_assert(decltype(p)::template valid<"","t","name">()); return f_writes(p.template first<"t">(), p.template take<"name">()); } static auto f_writes(const Vec<String>& v_t, const String& v_name) -> bool { CallDepth bija_depth;
auto own_i = Int{0}; auto& v_i = own_i;
while ((v_i < bija_length(v_t))) {
if ((v_t.at(v_i) == v_name)) {
if (((v_i > Int{0}) && ((v_t.at((v_i - Int{1})) == (String("!"))) || (v_t.at((v_i - Int{1})) == (String("#")))))) {
return true;
}
if (((v_i == Int{0}) && (bija_length(v_t) > Int{1}))) {
String own_op = text(v_t.at(Int{1})); auto& v_op = read_binding(own_op);
if (((((((v_op == (String("="))) || (v_op == (String("+=")))) || (v_op == (String("-=")))) || (v_op == (String("*=")))) || (v_op == (String("/=")))) || (v_op == (String("%="))))) {
return true;
}
if ((((v_op == (String("."))) || (v_op == (String("[")))) && bija_contains(v_t, (String("="))))) {
return true;
}
}
}
v_i += Int{1};
}
return false;
}
static auto named_getter_field(auto p) { static_assert(decltype(p)::template valid<"","lines","method">()); return f_getter_field(p.template first<"lines">(), p.template take<"method">()); } static auto f_getter_field(const Vec<String>& v_lines, const String& v_method) -> String { CallDepth bija_depth;
String own_field = (String("")); auto& v_field = own_field;
auto own_i = Int{0}; auto& v_i = own_i;
while ((v_i < bija_length(v_lines))) {
auto own_d = f_indent_of(v_lines.at(v_i)); auto& v_d = read_binding(own_d);
auto own_header = f_lex(v_lines.at(v_i),v_d); auto& v_header = read_binding(own_header);
v_i += Int{1};
if ((((bija_length(v_header) < Int{2}) || (v_header.at(Int{0}) != (String("fn")))) || (v_header.at(Int{1}) != v_method))) {
continue;
}
if ((((v_field != (String(""))) || (v_d != Int{1})) || ((v_i + Int{1}) >= bija_length(v_lines)))) {
return (String(""));
}
auto own_body = f_lex(v_lines.at(v_i),(v_d + Int{1})); auto& v_body = read_binding(own_body);
auto own_end = f_lex(v_lines.at((v_i + Int{1})),v_d); auto& v_end = read_binding(own_end);
if ((((((((bija_length(v_body) != Int{5}) || (v_body.at(Int{0}) != (String("return")))) || (v_body.at(Int{1}) != (String("!")))) || (v_body.at(Int{2}) != (String("self")))) || (v_body.at(Int{3}) != (String(".")))) || (bija_length(v_end) != Int{1})) || (v_end.at(Int{0}) != (String("."))))) {
return (String(""));
}
v_field = text(v_body.at(Int{4}));
}
return std::move(own_field);
}
static auto named_touches(auto p) { static_assert(decltype(p)::template valid<"","t","owner","field">()); return f_touches(p.template first<"t">(), p.template take<"owner">(), p.template take<"field">()); } static auto f_touches(const Vec<String>& v_t, const String& v_owner, const String& v_field) -> bool { CallDepth bija_depth;
if ((v_field == (String("")))) {
return f_uses(v_t,v_owner);
}
auto own_i = Int{0}; auto& v_i = own_i;
while ((v_i < bija_length(v_t))) {
if (((v_t.at(v_i) == v_owner) && ((v_i == Int{0}) || (v_t.at((v_i - Int{1})) != (String(".")))))) {
if (((((v_i + Int{2}) >= bija_length(v_t)) || (v_t.at((v_i + Int{1})) != (String(".")))) || (v_t.at((v_i + Int{2})) == v_field))) {
return true;
}
if ((((v_i + Int{3}) < bija_length(v_t)) && (v_t.at((v_i + Int{3})) == (String("("))))) {
return true;
}
}
v_i += Int{1};
}
return false;
}
static auto named_view_conflict(auto p) { static_assert(decltype(p)::template valid<"","lines","line","depth","owner","alias_name","exclusive","field">()); return f_view_conflict(p.template first<"lines">(), p.template take<"line">(), p.template take<"depth">(), p.template take<"owner">(), p.template take<"alias_name">(), p.template take<"exclusive">(), p.template take<"field">()); } static auto f_view_conflict(const Vec<String>& v_lines, const Int& v_line, const Int& v_depth, const String& v_owner, const String& v_alias_name, const bool& v_exclusive, const String& v_field) -> Int { CallDepth bija_depth;
auto own_i = v_line; auto& v_i = own_i;
auto own_conflict = Int{0}; auto& v_conflict = own_conflict;
auto own_deferred = false; auto& v_deferred = own_deferred;
while ((v_i < bija_length(v_lines))) {
auto own_level = f_indent_of(v_lines.at(v_i)); auto& v_level = read_binding(own_level);
auto own_tokens = f_lex(v_lines.at(v_i),v_level); auto& v_tokens = read_binding(own_tokens);
v_i += Int{1};
if ((bija_length(v_tokens) == Int{0})) {
continue;
}
if ((v_level < v_depth)) {
break;
}
if ((f_uses(v_tokens,v_alias_name) && (v_tokens.at(Int{0}) == (String("defer"))))) {
v_deferred = true;
}
if ((((v_conflict == Int{0}) && f_touches(v_tokens,v_owner,v_field)) && (v_exclusive || f_writes(v_tokens,v_owner)))) {
v_conflict = v_i;
}
if (((v_conflict != Int{0}) && (v_deferred || f_uses(v_tokens,v_alias_name)))) {
return v_conflict;
}
}
return Int{0};
}
static auto named_invalid_access(auto p) { static_assert(decltype(p)::template valid<"","lines","t","line","indent","views">()); return f_invalid_access(p.template first<"lines">(), p.template take<"t">(), p.template take<"line">(), p.template take<"indent">(), p.template take<"views">()); } static auto f_invalid_access(const Vec<String>& v_lines, const Vec<String>& v_t, const Int& v_line, const Int& v_indent, const Vec<String>& v_views) -> Int { CallDepth bija_depth;
auto own_n = bija_length(v_t); auto& v_n = read_binding(own_n);
if (((v_t.at(Int{0}) == (String("fn"))) || (v_t.at(Int{0}) == (String("return"))))) {
return Int{0};
}
auto own_i = Int{0}; auto& v_i = own_i;
while (((v_i + Int{1}) < v_n)) {
if (((v_t.at(v_i) == (String("#"))) && f_identifier(v_t.at((v_i + Int{1}))))) {
String own_name = text(v_t.at((v_i + Int{1}))); auto& v_name = read_binding(own_name);
auto own_j = (v_i + Int{2}); auto& v_j = own_j;
while ((v_j < v_n)) {
if (((v_t.at(v_j) == v_name) && (v_t.at((v_j - Int{1})) != (String("."))))) {
return v_line;
}
v_j += Int{1};
}
auto own_bad = f_after_move(v_lines,v_line,v_indent,v_name); auto& v_bad = read_binding(own_bad);
if ((v_bad != Int{0})) {
return v_bad;
}
}
v_i += Int{1};
}
if ((((v_n > Int{7}) && (v_t.at(Int{0}) == (String("let")))) && (v_t.at(Int{2}) == (String("="))))) {
if (((((v_t.at(Int{3}) == (String("!"))) || (v_t.at(Int{3}) == (String("&")))) && (v_t.at(Int{5}) == (String(".")))) && ((v_t.at(Int{6}) == (String("slice"))) || bija_contains(v_views, v_t.at(Int{6}))))) {
String own_field = (String("")); auto& v_field = own_field;
if (((((v_t.at(Int{6}) != (String("slice"))) && (v_n == Int{9})) && (v_t.at(Int{7}) == (String("(")))) && (v_t.at(Int{8}) == (String(")"))))) {
v_field = f_getter_field(v_lines,v_t.at(Int{6}));
}
return f_view_conflict(v_lines,v_line,v_indent,v_t.at(Int{4}),v_t.at(Int{1}),(v_t.at(Int{3}) == (String("!"))),v_field);
}
if (((bija_contains(v_views, v_t.at(Int{3})) && (v_t.at(Int{4}) == (String("(")))) && (v_t.at(Int{5}) == (String("!"))))) {
return f_view_conflict(v_lines,v_line,v_indent,v_t.at(Int{6}),v_t.at(Int{1}),true,(String("")));
}
}
return Int{0};
}
static auto named_loan_slots(auto p) { static_assert(decltype(p)::template valid<"","t","close","write">()); return f_loan_slots(p.template first<"t">(), p.template take<"close">(), p.template take<"write">()); } static auto f_loan_slots(const Vec<String>& v_t, const Int& v_close, const bool& v_write) -> Vec<String> { CallDepth bija_depth;
Vec<String> own_names = {}; auto& v_names = own_names;
auto own_i = Int{2}; auto& v_i = own_i;
while (((v_i < v_close) && (v_t.at(v_i) != (String("("))))) {
v_i += Int{1};
}
v_i += Int{1};
while ((v_i < v_close)) {
auto own_end = f_comma(v_t,v_i,v_close); auto& v_end = read_binding(own_end);
auto own_eligible = true; auto& v_eligible = own_eligible;
auto own_mutable = false; auto& v_mutable = own_mutable;
auto own_key = v_i; auto& v_key = own_key;
if (((v_t.at(v_i) == (String("!"))) || (v_t.at(v_i) == (String("#"))))) {
v_key += Int{1};
}
auto own_pos = v_i; auto& v_pos = own_pos;
while ((v_pos < v_end)) {
if ((v_t.at(v_pos) == (String("#")))) {
v_eligible = false;
}
if ((v_t.at(v_pos) == (String("!")))) {
v_mutable = true;
}
v_pos += Int{1};
}

if (((v_eligible && (v_key < v_end)) && (bija_not(v_write) || v_mutable))) {
v_names.push(text(v_t.at(v_key)));
} else {
v_names.push((String("")));
}
v_i = (v_end + Int{1});
}
return std::move(own_names);
}
static auto named_loan_contract(auto p) { static_assert(decltype(p)::template valid<"","t","close","mark","lines","line","depth","exported">()); return f_loan_contract(p.template first<"t">(), p.template take<"close">(), p.template take<"mark">(), p.template take<"lines">(), p.template take<"line">(), p.template take<"depth">(), p.template take<"exported">()); } static auto f_loan_contract(const Vec<String>& v_t, const Int& v_close, const Int& v_mark, const Vec<String>& v_lines, const Int& v_line, const Int& v_depth, const bool& v_exported) -> Result<String, String> { CallDepth bija_depth;
auto own_write = (v_t.at((v_close + Int{1})) == (String("!"))); auto& v_write = read_binding(own_write);
auto own_names = f_loan_slots(v_t,v_close,v_write); auto& v_names = read_binding(own_names);
auto own_eligible = Int{0}; auto& v_eligible = own_eligible;
for (const auto v_name : snapshot(v_names)) {
if ((v_name != (String("")))) {
v_eligible += Int{1};
}
}
auto own_explicit = (v_mark < (bija_length(v_t) - Int{1})); auto& v_explicit = read_binding(own_explicit);
if (((v_exported && bija_not(v_explicit)) && (v_eligible > Int{1}))) {
return Err{(String("E_FROM"))};
}
Vec<String> own_declared = {}; auto& v_declared = own_declared;
if (v_explicit) {
auto own_j = (v_mark + Int{1}); auto& v_j = own_j;
while ((v_j < (bija_length(v_t) - Int{1}))) {
String own_key = text(v_t.at(v_j)); auto& v_key = read_binding(own_key);
if ((bija_not(bija_contains(v_names, v_key)) || bija_contains(v_declared, v_key))) {
return Err{(String("E_FROM"))};
}
v_declared.push(std::move(own_key));
v_j += Int{1};
if ((v_j == (bija_length(v_t) - Int{1}))) {
break;
}
if (((v_t.at(v_j) != (String(","))) || ((v_j + Int{2}) >= bija_length(v_t)))) {
return Err{(String("E_FROM"))};
}
v_j += Int{1};
}
if ((bija_length(v_declared) == Int{0})) {
return Err{(String("E_FROM"))};
}
}
Vec<String> own_found = {}; auto& v_found = own_found;
Vec<String> own_aliases = {}; auto& v_aliases = own_aliases;
Vec<String> own_origins = {}; auto& v_origins = own_origins;
auto own_i = v_line; auto& v_i = own_i;
while ((v_i < bija_length(v_lines))) {
auto own_level = f_indent_of(v_lines.at(v_i)); auto& v_level = read_binding(own_level);
auto own_body = f_lex(v_lines.at(v_i),v_level); auto& v_body = read_binding(own_body);
v_i += Int{1};
auto own_count = bija_length(v_body); auto& v_count = read_binding(own_count);
if ((v_count == Int{0})) {
continue;
}
if ((v_level <= v_depth)) {
break;
}
if (((((((v_count >= Int{8}) && (v_body.at(Int{0}) == (String("let")))) && (v_body.at(Int{2}) == (String("=")))) && ((v_body.at(Int{3}) == (String("!"))) || (v_body.at(Int{3}) == (String("&"))))) && (v_body.at(Int{5}) == (String(".")))) && (v_body.at(Int{6}) == (String("slice"))))) {
v_aliases.push(text(v_body.at(Int{1})));
v_origins.push(text(v_body.at(Int{4})));
}
if ((v_body.at(Int{0}) != (String("return")))) {
continue;
}
auto own_start = Int{1}; auto& v_start = own_start;
if (((v_count > Int{1}) && (v_body.at(Int{1}) == (String("!"))))) {
v_start += Int{1};
}
if ((v_start >= v_count)) {
return Err{(String("E_LIFETIME"))};
}
String own_source = text(v_body.at(v_start)); auto& v_source = own_source;
if (((v_count > (v_start + Int{1})) && (v_body.at((v_start + Int{1})) == (String("("))))) {
return Err{(String("E_INFER_FROM"))};
}
auto own_j = Int{0}; auto& v_j = own_j;
while ((v_j < bija_length(v_aliases))) {
if ((v_source == v_aliases.at(v_j))) {
v_source = text(v_origins.at(v_j));
break;
}
v_j += Int{1};
}
if (bija_not(bija_contains(v_names, v_source))) {
return Err{(String("E_LIFETIME"))};
}
if ((v_explicit && bija_not(bija_contains(v_declared, v_source)))) {
return Err{(String("E_FROM"))};
}
if (bija_not(bija_contains(v_found, v_source))) {
v_found.push(text(v_source));
}
}
if (((bija_length(v_found) == Int{0}) || (v_write && ((bija_length(v_found) > Int{1}) || (bija_length(v_declared) > Int{1}))))) {
return Err{(String("E_FROM"))};
}
String own_label = (String("")); auto& v_label = own_label;
for (const auto v_key : snapshot(v_names)) {
if (((v_explicit && bija_contains(v_declared, v_key)) || (bija_not(v_explicit) && bija_contains(v_found, v_key)))) {
if ((v_label != (String("")))) {
v_label = (String("") + text(v_label) + String(", "));
}
v_label = (String("") + text(v_label) + String("") + text(v_key) + String(""));
}
}
return Ok{std::move(own_label)};
}
static auto named_call_conflict(auto p) { static_assert(decltype(p)::template valid<"","t","lines","line","depth","contracts">()); return f_call_conflict(p.template first<"t">(), p.template take<"lines">(), p.template take<"line">(), p.template take<"depth">(), p.template take<"contracts">()); } static auto f_call_conflict(const Vec<String>& v_t, const Vec<String>& v_lines, const Int& v_line, const Int& v_depth, const Vec<String>& v_contracts) -> Int { CallDepth bija_depth;
if (((((bija_length(v_t) < Int{7}) || (v_t.at(Int{0}) != (String("let")))) || (v_t.at(Int{2}) != (String("=")))) || (v_t.at(Int{4}) != (String("("))))) {
return Int{0};
}
for (const auto v_contract : snapshot(v_contracts)) {
auto own_slots = bija_split(v_contract, (String(":"))); auto& v_slots = read_binding(own_slots);
if ((v_t.at(Int{3}) != v_slots.at(Int{0}))) {
continue;
}
auto own_roots = bija_split(v_slots.at(Int{1}), (String(", "))); auto& v_roots = read_binding(own_roots);
auto own_start = Int{5}; auto& v_start = own_start;
auto own_index = Int{2}; auto& v_index = own_index;
while (((v_start < (bija_length(v_t) - Int{1})) && (v_index < bija_length(v_slots)))) {
auto own_end = f_comma(v_t,v_start,(bija_length(v_t) - Int{1})); auto& v_end = read_binding(own_end);
String own_key = text(v_slots.at(v_index)); auto& v_key = own_key;
if ((((v_start + Int{2}) < v_end) && (v_t.at((v_start + Int{1})) == (String("="))))) {
v_key = text(v_t.at(v_start));
v_start += Int{2};
}
if ((((v_end == (v_start + Int{1})) && bija_contains(v_roots, v_key)) && f_identifier(v_t.at(v_start)))) {
auto own_bad = f_view_conflict(v_lines,v_line,v_depth,v_t.at(v_start),v_t.at(Int{1}),false,(String(""))); auto& v_bad = read_binding(own_bad);
if ((v_bad != Int{0})) {
return v_bad;
}
}
v_index += Int{1};
v_start = (v_end + Int{1});
}
}
return Int{0};
}
static auto f_translate() -> Result<Int, String> { CallDepth bija_depth;
auto own_reserved = array_of((String("struct")),(String("interface")),(String("pub")),(String("import")),(String("from")),(String("Some")),(String("None")),(String("Ok")),(String("Err")),(String("Array")),(String("List")),(String("Box")),(String("AllocError")),(String("Option")),(String("Result")),(String("try")),(String("enum")),(String("unsafe")),(String("fn")),(String("defer")),(String("return")),(String("let")),(String("var")),(String("const")),(String("if")),(String("default")),(String("when")),(String("match")),(String("break")),(String("continue")),(String("for")),(String("in")),(String("alias")),(String("as")),(String("and")),(String("or")),(String("not")),(String("true")),(String("false")),(String("Int")),(String("UInt")),(String("I64")),(String("I8")),(String("I16")),(String("I32")),(String("U16")),(String("U32")),(String("U64")),(String("Bool")),(String("String")),(String("Char")),(String("Byte")),(String("U8")),(String("Unit"))); auto& v_reserved = read_binding(own_reserved);
auto own_library = bija_contains(f_args(), (String("--module"))); auto& v_library = read_binding(own_library);
if (bija_not(v_library)) {
f_prelude();
}
Vec<String> own_blocks = {(String("top")),}; auto& v_blocks = own_blocks;
auto own_line = Int{0}; auto& v_line = own_line;
auto own_script = false; auto& v_script = own_script;
String own_record = (String("")); auto& v_record = own_record;
auto own_generic_record = false; auto& v_generic_record = own_generic_record;
String own_field_keys = (String("")); auto& v_field_keys = own_field_keys;
String own_field_init = (String("")); auto& v_field_init = own_field_init;
String own_field_args = (String("")); auto& v_field_args = own_field_args;
auto own_declarations = false; auto& v_declarations = own_declarations;
String own_tags = (String("")); auto& v_tags = own_tags;
String own_variants = (String("")); auto& v_variants = own_variants;
Vec<String> own_active = {}; auto& v_active = own_active;
Vec<Int> own_levels = {}; auto& v_levels = own_levels;
Vec<String> own_views = {}; auto& v_views = own_views;
Vec<String> own_contracts = {}; auto& v_contracts = own_contracts;
auto own_physical = ({ auto checked = f_source_lines(); if (checked.is_Err()) return Err{checked.get_Err()}; checked.get_Ok(); }); auto& v_physical = read_binding(own_physical);
auto own_lines = ({ auto checked = f_fmt_pass(v_physical,false,true); if (checked.is_Err()) return Err{checked.get_Err()}; checked.get_Ok(); }); auto& v_lines = read_binding(own_lines);
for (;;) {
if ((v_line == bija_length(v_lines))) {
if ((bija_length(v_blocks) != Int{1})) {
f_print((String("#error E_END ") + text((v_line + Int{1})) + String(" 1 ブロックの開始行に揃えて終端の . を書いてください")));
return Ok{Int{0}};
}
if (v_script) {
f_print((String("}")));
}
if (bija_not(v_library)) {
if (bija_contains(f_args(), (String("--contracts")))) {
f_print((String("};")));
return Ok{Int{0}};
}
f_finish();
}
return Ok{Int{0}};
}
String own_text = text(v_lines.at(v_line)); auto& v_text = read_binding(own_text);
v_line += Int{1};
auto own_begin = v_line; auto& v_begin = read_binding(own_begin);
auto own_indent = f_indent_of(v_text); auto& v_indent = read_binding(own_indent);
auto own_t = f_lex(v_text,v_indent); auto& v_t = own_t;
if ((bija_length(v_t) == Int{0})) {
continue;
}
String own_original = text(v_physical.at((v_begin - Int{1}))); auto& v_original = read_binding(own_original);
auto own_offset = Int{0}; auto& v_offset = own_offset;
while (((f_ch(v_original,v_offset) == (String(" "))) || (f_ch(v_original,v_offset) == (String("\t"))))) {
v_offset += Int{1};
}
auto own_exported = (v_t.at(Int{0}) == (String("pub"))); auto& v_exported = read_binding(own_exported);
if (v_exported) {
v_t = f_lex(v_text,(v_indent + Int{3}));
if ((bija_length(v_t) == Int{0})) {
return Ok{v_line};
}
}
auto own_depth_open = f_balance(v_t); auto& v_depth_open = own_depth_open;
while ((v_line < bija_length(v_lines))) {
String own_next_line = text(v_lines.at(v_line)); auto& v_next_line = read_binding(own_next_line);
auto own_next_indent = f_indent_of(v_next_line); auto& v_next_indent = read_binding(own_next_indent);
auto own_pipe = ((f_ch(v_next_line,v_next_indent) == (String("|"))) && (f_ch(v_next_line,(v_next_indent + Int{1})) == (String(">")))); auto& v_pipe = read_binding(own_pipe);
String own_last = text(v_t.at((bija_length(v_t) - Int{1}))); auto& v_last = read_binding(own_last);
auto own_continued = (f_precedence(v_last) > Int{0}); auto& v_continued = read_binding(own_continued);
if ((((v_depth_open == Int{0}) && bija_not(v_pipe)) && bija_not(v_continued))) {
break;
}
if ((v_depth_open < Int{0})) {
return Ok{v_line};
}
auto own_extra = f_lex(v_next_line,v_next_indent); auto& v_extra = read_binding(own_extra);
v_line += Int{1};
if ((bija_length(v_extra) == Int{0})) {
continue;
}
auto own_closing = ((v_extra.at(Int{0}) == (String(")"))) || (v_extra.at(Int{0}) == (String("]")))); auto& v_closing = read_binding(own_closing);
if ((v_last == (String(",")))) {
return Ok{v_line};
}
if ((((((v_depth_open > Int{0}) && bija_not(v_closing)) && bija_not(v_continued)) && (v_last != (String("(")))) && (v_last != (String("["))))) {
v_t.push((String(",")));
}
for (const auto v_part : snapshot(v_extra)) {
v_t.push(text(v_part));
}
v_depth_open += f_balance(v_extra);
}
if ((v_depth_open != Int{0})) {
f_print((String("#error E_SYNTAX ") + text(v_begin) + String(" ") + text((v_offset + Int{1})) + String(" 丸括弧と角括弧の対応を確認してください")));
return Ok{Int{0}};
}
auto own_n = bija_length(v_t); auto& v_n = own_n;
auto own_depth = (bija_length(v_blocks) - Int{1}); auto& v_depth = read_binding(own_depth);
String own_kind = text(v_blocks.at(v_depth)); auto& v_kind = read_binding(own_kind);
String own_head = text(v_t.at(Int{0})); auto& v_head = read_binding(own_head);
auto own_header = (v_t.at((v_n - Int{1})) == (String(":"))); auto& v_header = read_binding(own_header);
auto own_loop_test = (((v_head == (String("for"))) && (v_n > Int{2})) && (v_t.at(Int{2}) != (String("in")))); auto& v_loop_test = read_binding(own_loop_test);
auto own_arm_test = ((v_kind == (String("when"))) || ((v_kind == (String("branch"))) && (v_indent == (v_depth - Int{1})))); auto& v_arm_test = read_binding(own_arm_test);
if (((v_header && (((v_head == (String("if"))) || v_loop_test) || v_arm_test)) && f_invalid_condition(v_t))) {
f_print((String("#error E_CONDITION ") + text(v_begin) + String(" ") + text((v_offset + Int{1})) + String(" 同じ条件式で可変借用と and・or は併用できません。毎回変更するなら先に let で結果を受け、条件付きなら if の中で変更してください")));
return Ok{Int{0}};
}
if ((v_head == (String("const")))) {
f_print((String("#error E_RESERVED ") + text(v_begin) + String(" ") + text((v_offset + Int{1})) + String(" const は廃止されました。let を使ってください")));
return Ok{Int{0}};
}
while (((bija_length(v_levels) > Int{0}) && (v_levels.at((bija_length(v_levels) - Int{1})) > v_indent))) {
v_levels.pop();
v_active.pop();
}
if ((((v_n >= Int{2}) && (((v_head == (String("let"))) || (v_head == (String("var")))) || (v_head == (String("fn"))))) && (v_t.at(Int{1}) != (String("("))))) {
String own_name = text(v_t.at(Int{1})); auto& v_name = read_binding(own_name);
if ((v_head != (String("fn")))) {
if (bija_contains(v_active, v_name)) {
f_print((String("#error E_DUP ") + text(v_begin) + String(" ") + text(((v_offset + char_count(v_head)) + Int{2})) + String(" ") + text(v_name) + String(" は宣言済みです。別の名前を使ってください")));
return Ok{Int{0}};
}
v_active.push(text(v_name));
v_levels.push(v_indent);
}
if ((bija_contains(v_reserved, v_name) || bija_not(f_identifier(v_name)))) {
auto own_start = v_offset; auto& v_start = own_start;
if (v_exported) {
v_start += Int{3};
}
while (((f_ch(v_original,v_start) == (String(" "))) || (f_ch(v_original,v_start) == (String("\t"))))) {
v_start += Int{1};
}
v_start += char_count(v_head);
while (((f_ch(v_original,v_start) == (String(" "))) || (f_ch(v_original,v_start) == (String("\t"))))) {
v_start += Int{1};
}
if ((v_name == (String("default")))) {
f_print((String("#error E_RESERVED ") + text(v_begin) + String(" ") + text((v_start + Int{1})) + String(" default は when と match の末尾の分岐に使います。名前には fallback などを使ってください")));
return Ok{Int{0}};
}
if (bija_not(f_identifier(v_name))) {
f_print((String("#error E_NAME ") + text(v_begin) + String(" ") + text((v_start + Int{1})) + String(" 名前は英字または _ で始めてください")));
return Ok{Int{0}};
}
f_print((String("#error E_RESERVED ") + text(v_begin) + String(" ") + text((v_start + Int{1})) + String(" ") + text(v_name) + String(" は名前に使えません。例えば ") + text(v_name) + String("_value に変更してください")));
return Ok{Int{0}};
}
}
if (((v_head == (String("fn"))) && (v_n >= Int{6}))) {
auto own_pos = (v_n - Int{2}); auto& v_pos = own_pos;
while (((v_pos > Int{1}) && (v_t.at(v_pos) != (String(")"))))) {
v_pos -= Int{1};
}
auto own_mark = (v_n - Int{1}); auto& v_mark = own_mark;
while (((v_mark > v_pos) && (v_t.at(v_mark) != (String("from"))))) {
v_mark -= Int{1};
}
if ((v_mark == v_pos)) {
v_mark = (v_n - Int{1});
}
if (((((v_pos + Int{1}) < v_n) && ((v_t.at((v_pos + Int{1})) == (String("!"))) || (v_t.at((v_pos + Int{1})) == (String("&"))))) && (v_kind != (String("interface"))))) {
String own_name = text(v_t.at(Int{1})); auto& v_name = read_binding(own_name);
String own_qualified = text(v_name); auto& v_qualified = own_qualified;
if ((v_indent > Int{0})) {
v_qualified = (String("") + text(v_record) + String(".") + text(v_name) + String(""));
}
String own_mode = (String("推論")); auto& v_mode = own_mode;
auto own_column = (v_offset + Int{4}); auto& v_column = own_column;
if (v_exported) {
v_column += Int{4};
}
if ((v_mark < (v_n - Int{1}))) {
v_mode = (String("明記"));
}
{ auto matched = f_loan_contract(v_t,v_pos,v_mark,v_lines,v_line,v_indent,v_exported);
if (matched.is_Err()) { auto own_code = matched.get_Err(); const auto& v_code = own_code;
if ((v_code == (String("E_LIFETIME")))) {
f_print((String("#error E_LIFETIME ") + text(v_begin) + String(" ") + text(v_column) + String(" 戻り値の借用元は関数を抜けた後も使える引数にしてください")));
return Ok{Int{0}};
}
f_print((String("#error ") + text(v_code) + String(" ") + text(v_begin) + String(" ") + text(v_column) + String(" 戻り値の借用元を確認し、from に対応する引数名を書いてください")));
return Ok{Int{0}};
} else if (matched.is_Ok()) { auto own_label = matched.get_Ok(); const auto& v_label = own_label;
f_print((String("// bija_borrow ") + text(v_begin) + String(":") + text(v_column) + String(" ") + text(v_qualified) + String("  from ") + text(v_label) + String(" (") + text(v_mode) + String(")")));
if ((v_t.at((v_pos + Int{1})) == (String("!")))) {
v_views.push(text(v_name));
}
if (((v_indent == Int{0}) && (v_t.at((v_pos + Int{1})) == (String("&"))))) {
auto own_contract = (String("") + text(v_name) + String(":") + text(v_label) + String("")); auto& v_contract = own_contract;
for (const auto v_slot : snapshot(f_loan_slots(v_t,v_pos,false))) {
v_contract = (String("") + text(v_contract) + String(":") + text(v_slot) + String(""));
}
v_contracts.push(std::move(own_contract));
}
} else { trap("incomplete match"); } }
if ((v_mark < (v_n - Int{1}))) {
while ((bija_length(v_t) > v_mark)) {
v_t.pop();
}
v_t.push((String(":")));
v_n = bija_length(v_t);
}
}
if ((v_mark < (v_n - Int{1}))) {
f_print((String("#error E_FROM ") + text(v_begin) + String(" ") + text((v_offset + Int{1})) + String(" from は借用を返す関数だけに指定できます")));
return Ok{Int{0}};
}
}
if ((((((((((v_kind == (String("fn"))) || (v_kind == (String("if")))) || (v_kind == (String("for")))) || (v_kind == (String("branch")))) || (v_kind == (String("arm")))) || (v_kind == (String("cases")))) || (v_kind == (String("fallback")))) || (v_kind == (String("fallback_case")))) || v_script)) {
auto own_bad = f_invalid_access(v_lines,v_t,v_line,v_indent,v_views); auto& v_bad = own_bad;
if ((v_bad == Int{0})) {
v_bad = f_call_conflict(v_t,v_lines,v_line,v_indent,v_contracts);
}
if ((v_bad != Int{0})) {
f_print((String("#error E_BORROW ") + text(v_bad) + String(" 1 ") + text(v_begin) + String("行目の移動または借用と競合します。移動前か借用の最後の使用後に操作してください")));
return Ok{Int{0}};
}
}
if (((v_n == Int{1}) && (v_head == (String("."))))) {
if (((((v_depth == Int{0}) || (v_kind == (String("match")))) || (v_kind == (String("when")))) || (f_missing_arm(v_kind) != (String(""))))) {
return Ok{v_line};
}
if (((v_kind == (String("cases"))) || (v_kind == (String("fallback_case"))))) {
if ((v_indent != (v_depth - Int{2}))) {
return Ok{v_line};
}
f_print((String("break; } } }")));
v_blocks.pop();
v_blocks.pop();
continue;
}
if ((v_kind == (String("enum")))) {
if (((v_indent != (v_depth - Int{1})) || (v_tags == (String(""))))) {
return Ok{v_line};
}
f_print((String("struct T_") + text(v_record) + String(" { enum class Tag { ") + text(v_tags) + String(" }; Tag tag; ") + text(v_variants) + String(" };")));
v_blocks.pop();
continue;
}
if ((((v_kind == (String("arm"))) || (v_kind == (String("branch")))) || (v_kind == (String("fallback"))))) {
if ((v_kind == (String("arm")))) {
f_print((String("} else { trap(\"incomplete match\"); } }")));
}
if (((v_kind == (String("branch"))) || (v_kind == (String("fallback"))))) {
f_print((String("}")));
if ((v_blocks.at((v_depth - Int{1})) == (String("match")))) {
f_print((String("}")));
}
}
v_blocks.pop();
if ((v_indent != (v_depth - Int{2}))) {
return Ok{v_line};
}
v_blocks.pop();
continue;
}
if ((v_indent != (v_depth - Int{1}))) {
return Ok{v_line};
}
v_blocks.pop();
if ((v_kind == (String("interface")))) {
f_print((String("};")));
continue;
}
if (((v_kind == (String("struct"))) || (v_kind == (String("methods"))))) {
if ((bija_not(v_generic_record) && (v_field_keys != (String(""))))) {
f_print((String("template<class... A> explicit T_") + text(v_record) + String("(Pack<A...> p) : ") + text(v_field_init) + String(" {}")));
}
f_print((String("};")));
f_print((String("template<class P> static auto make_") + text(v_record) + String("(P p) { static_assert(P::template valid<") + text(v_field_keys) + String(">());")));
if ((v_generic_record || (v_field_keys == (String(""))))) {
f_print((String("return T_") + text(v_record) + String("{") + text(v_field_args) + String("}; }")));
}
if ((bija_not(v_generic_record) && (v_field_keys != (String(""))))) {
f_print((String("return T_") + text(v_record) + String("{std::move(p)}; }")));
}
continue;
}
f_print((String("}")));
continue;
}
if (((v_header && (v_head == (String("else")))) && (v_n == Int{2}))) {
f_print((String("#error E_DEFAULT_ARM ") + text(v_begin) + String(" ") + text((v_offset + Int{1})) + String(" 末尾の分岐には else: の代わりに default: を使ってください")));
return Ok{Int{0}};
}
if (((v_header && (v_indent == (v_depth - Int{1}))) && ((v_kind == (String("fallback"))) || (v_kind == (String("fallback_case")))))) {
f_print((String("#error E_DEFAULT_ARM ") + text(v_begin) + String(" ") + text((v_offset + Int{1})) + String(" default: は分岐の最後に一度だけ書けます")));
return Ok{Int{0}};
}
if ((v_header && (v_head == (String("default"))))) {
if (((v_kind == (String("when"))) || (v_kind == (String("match"))))) {
f_print((String("#error E_DEFAULT_ARM ") + text(v_begin) + String(" ") + text((v_offset + Int{1})) + String(" default: の前に条件または候補が必要です")));
return Ok{Int{0}};
}
if (((v_n != Int{2}) || (v_indent != (v_depth - Int{1})))) {
return Ok{v_line};
}
if ((v_kind == (String("cases")))) {
f_print((String("break; } default: {")));
v_blocks.pop();
v_blocks.push((String("fallback_case")));
continue;
}
if (((v_kind == (String("branch"))) || (f_missing_arm(v_kind) != (String(""))))) {
f_print((String("} else {")));
v_blocks.pop();
v_blocks.push((String("fallback")));
continue;
}
return Ok{v_line};
}
if ((((v_kind == (String("cases"))) && (v_indent == (v_depth - Int{1}))) && v_header)) {
auto own_label = f_variant_case(v_t,v_n); auto& v_label = read_binding(own_label);
f_print((String("break; } ") + text(v_label) + String("")));
continue;
}
if ((((f_missing_arm(v_kind) != (String(""))) && (v_indent == (v_depth - Int{1}))) && v_header)) {
if ((v_head != v_kind)) {
return Ok{v_line};
}
v_blocks.pop();
v_blocks.push((String("arm")));
auto own_next = f_pattern(v_t,v_n); auto& v_next = read_binding(own_next);
f_print((String("} else ") + text(v_next) + String("")));
continue;
}
if ((((v_kind == (String("branch"))) && (v_indent == (v_depth - Int{1}))) && v_header)) {
auto own_test = f_expr(v_t,Int{0},(v_n - Int{1})); auto& v_test = read_binding(own_test);
f_print((String("} else if (") + text(v_test) + String(") {")));
continue;
}
if ((v_indent != v_depth)) {
f_print((String("#error E_SYNTAX ") + text(v_begin) + String(" ") + text((v_offset + Int{1})) + String(" ブロックの構造を確認してください")));
return Ok{Int{0}};
}
if ((v_kind == (String("enum")))) {
if (bija_not(f_identifier(v_head))) {
return Ok{v_line};
}
auto own_entry = f_variant(v_t,v_n,v_record); auto& v_entry = read_binding(own_entry);
v_tags = (String("") + text(v_tags) + String("k_") + text(v_head) + String(","));
v_variants = (String("") + text(v_variants) + String(" ") + text(v_entry) + String(""));
continue;
}
if (((((((v_depth == Int{0}) && (v_head == (String("import")))) && (v_n == Int{2})) && f_identifier(v_t.at(Int{1}))) && bija_not(v_declarations)) && bija_not(v_script))) {
String own_module = text(v_t.at(Int{1})); auto& v_module = read_binding(own_module);
f_print((String("// bija_import ") + text(v_module) + String("")));
f_print((String("private: using M_") + text(v_module) + String(" = Unit_") + text(v_module) + String("; static inline M_") + text(v_module) + String(" v_") + text(v_module) + String(";")));
f_print((String("public:")));
continue;
}
if ((v_library && (((v_depth == Int{0}) || (v_kind == (String("struct")))) || (v_kind == (String("methods")))))) {
if (v_exported) {
f_print((String("public:")));
}
if (bija_not(v_exported)) {
f_print((String("private:")));
}
}
if ((v_kind == (String("exclusive")))) {
if (((((((v_n != Int{5}) || (v_head != (String("return")))) || (v_t.at(Int{1}) != (String("!")))) || (v_t.at(Int{2}) != (String("self")))) || (v_t.at(Int{3}) != (String(".")))) || bija_not(f_identifier(v_t.at(Int{4}))))) {
return Ok{v_line};
}
}
if ((v_kind == (String("interface")))) {
f_print(f_requirement(v_t,v_n));
continue;
}
if (((v_kind == (String("struct"))) || (v_kind == (String("methods"))))) {
if (((v_head == (String("fn"))) && v_header)) {
if ((v_kind == (String("struct")))) {
f_print((String("")));
v_blocks.pop();
v_blocks.push((String("methods")));
}
if ((v_t.at(Int{1}) == (String("drop")))) {
if (((((v_n != Int{7}) || (v_t.at(Int{3}) != (String("!")))) || (v_t.at(Int{4}) != (String("self")))) || v_generic_record)) {
return Ok{v_line};
}
f_print((String("Live live; T_") + text(v_record) + String("(T_") + text(v_record) + String("&&) = default;")));
f_print((String("~T_") + text(v_record) + String("() noexcept(false) { if (live.active && !std::uncaught_exceptions()) mut_drop(); }")));
}
f_print(f_signature(v_t,v_n));
if (((v_n >= Int{8}) && (v_t.at((v_n - Int{3})) == (String("!"))))) {
v_blocks.push((String("exclusive")));
continue;
}
v_blocks.push((String("fn")));
continue;
}
if ((((v_kind == (String("struct"))) && f_identifier(v_head)) && (v_n > Int{1}))) {
auto own_eq = Int{1}; auto& v_eq = own_eq;
while (((v_eq < v_n) && (v_t.at(v_eq) != (String("="))))) {
v_eq += Int{1};
}
auto own_field = f_ty(v_t,Int{1},v_eq); auto& v_field = read_binding(own_field);
String own_fallback = (String("")); auto& v_fallback = own_fallback;
if ((v_eq < v_n)) {
v_fallback = f_expr(v_t,(v_eq + Int{1}),v_n);
}
if ((v_field_keys != (String("")))) {
v_field_keys = (String("") + text(v_field_keys) + String(","));
v_field_init = (String("") + text(v_field_init) + String(","));
v_field_args = (String("") + text(v_field_args) + String(","));
}
auto own_item = (String("p.template take<\"") + text(v_head) + String("\">(") + text(v_fallback) + String(")")); auto& v_item = read_binding(own_item);
v_field_keys = (String("") + text(v_field_keys) + String("\"") + text(v_head) + String("\""));
v_field_init = (String("") + text(v_field_init) + String("v_") + text(v_head) + String("(") + text(v_item) + String(")"));
v_field_args = (String("") + text(v_field_args) + String("") + text(v_item) + String(""));
f_print((String("") + text(v_field) + String(" v_") + text(v_head) + String(";")));
continue;
}
return Ok{v_line};
}
if (((v_kind == (String("match"))) && v_header)) {
if ((((v_n >= Int{4}) && (v_t.at(Int{1}) == (String(".")))) || f_digit(f_ch(v_head,Int{0})))) {
if (f_digit(f_ch(v_head,Int{0}))) {
f_print((String("switch (matched.n) {")));
}
if (bija_not(f_digit(f_ch(v_head,Int{0})))) {
f_print((String("switch (matched.tag) {")));
}
f_print(f_variant_case(v_t,v_n));
v_blocks.push((String("cases")));
continue;
}
auto own_missing = f_missing_arm(v_head); auto& v_missing = read_binding(own_missing);
if ((v_missing == (String("")))) {
return Ok{v_line};
}
f_print(f_pattern(v_t,v_n));
v_blocks.push(std::move(own_missing));
continue;
}
if (((v_kind == (String("when"))) && v_header)) {
auto own_test = f_expr(v_t,Int{0},(v_n - Int{1})); auto& v_test = read_binding(own_test);
f_print((String("if (") + text(v_test) + String(") {")));
v_blocks.push((String("branch")));
continue;
}
if (((((((((v_depth == Int{0}) && bija_not(v_script)) && (v_head != (String("fn")))) && (v_head != (String("alias")))) && (v_head != (String("struct")))) && (v_head != (String("enum")))) && (v_head != (String("interface")))) && bija_not(v_declarations))) {
if (v_library) {
return Ok{v_line};
}
v_script = true;
f_print((String("void f_main() { CallDepth bija_depth;")));
}
if (((v_depth == Int{0}) && bija_not(v_script))) {
v_declarations = true;
if (((((v_head == (String("enum"))) && (v_n == Int{3})) && v_header) && f_identifier(v_t.at(Int{1})))) {
v_record = text(v_t.at(Int{1}));
v_tags = (String(""));
v_variants = (String(""));
v_blocks.push((String("enum")));
continue;
}
if (((((v_head == (String("interface"))) && (v_n == Int{3})) && v_header) && f_identifier(v_t.at(Int{1})))) {
String own_name = text(v_t.at(Int{1})); auto& v_name = read_binding(own_name);
f_print((String("template<class Subject> static constexpr bool is_") + text(v_name) + String(" = requires(Subject& obj) {")));
v_blocks.push((String("interface")));
continue;
}
if (((((v_head == (String("struct"))) && (v_n >= Int{3})) && v_header) && f_identifier(v_t.at(Int{1})))) {
v_record = text(v_t.at(Int{1}));
v_generic_record = (v_n != Int{3});
v_field_keys = (String(""));
v_field_init = (String(""));
v_field_args = (String(""));
auto own_prefix = f_type_prefix(v_t,(v_n - Int{1})); auto& v_prefix = read_binding(own_prefix);
f_print((String("") + text(v_prefix) + String("struct T_") + text(v_record) + String(" {")));
v_blocks.push((String("struct")));
continue;
}
if ((((v_head == (String("alias"))) && (v_n > Int{3})) && f_identifier(v_t.at(Int{1})))) {
auto own_eq = Int{2}; auto& v_eq = own_eq;
while (((v_eq < v_n) && (v_t.at(v_eq) != (String("="))))) {
v_eq += Int{1};
}
if ((v_eq >= (v_n - Int{1}))) {
return Ok{v_line};
}
auto own_prefix = f_type_prefix(v_t,v_eq); auto& v_prefix = read_binding(own_prefix);
String own_name = text(v_t.at(Int{1})); auto& v_name = read_binding(own_name);
auto own_target = f_ty(v_t,(v_eq + Int{1}),v_n); auto& v_target = read_binding(own_target);
f_print((String("") + text(v_prefix) + String("using T_") + text(v_name) + String(" = ") + text(v_target) + String(";")));
continue;
}
if ((bija_not(v_header) || (v_head != (String("fn"))))) {
return Ok{v_line};
}
f_print(f_signature(v_t,v_n));
v_blocks.push((String("fn")));
continue;
}
if (bija_not(v_header)) {
f_print(f_statement(v_t,v_n,v_line));
continue;
}
if (((v_head == (String("when"))) && (v_n == Int{2}))) {
f_print((String("")));
v_blocks.push((String("when")));
continue;
}
if ((((v_head == (String("for"))) && (v_n > Int{4})) && (v_t.at(Int{2}) == (String("in"))))) {
f_print(f_iteration(v_t,v_n));
v_blocks.push((String("for")));
continue;
}
if (((v_head == (String("for"))) && (v_n == Int{2}))) {
f_print((String("for (;;) {")));
v_blocks.push((String("for")));
continue;
}
auto own_condition = f_expr(v_t,Int{1},(v_n - Int{1})); auto& v_condition = read_binding(own_condition);
if ((v_head == (String("for")))) {
f_print((String("while (") + text(v_condition) + String(") {")));
v_blocks.push((String("for")));
continue;
}
if (((v_head == (String("if"))) || (v_head == (String("match"))))) {
if ((v_head == (String("match")))) {
f_print((String("{ auto matched = ") + text(v_condition) + String(";")));
}
if ((v_head == (String("if")))) {
f_print((String("if (") + text(v_condition) + String(") {")));
}
v_blocks.push(std::move(own_head));
continue;
}
return Ok{v_line};
}
}
static auto named_fmt_space(auto p) { static_assert(decltype(p)::template valid<"","prev","word","prefix","signature">()); return f_fmt_space(p.template first<"prev">(), p.template take<"word">(), p.template take<"prefix">(), p.template take<"signature">()); } static auto f_fmt_space(const String& v_prev, const String& v_word, const bool& v_prefix, const bool& v_signature) -> bool { CallDepth bija_depth;
if (((v_prev == (String(""))) || v_prefix)) {
return false;
}
if (((v_signature && (v_prev == (String(")")))) && (v_word == (String("("))))) {
return true;
}
if ((((f_has((String(",:)]}.")),v_word) || (v_word == (String("..")))) || f_has((String("([{.")),v_prev)) || (v_prev == (String(".."))))) {
return false;
}
if (f_has((String("([{")),v_word)) {
if (((((((v_prev == (String("?"))) || (v_prev == (String(":")))) || (f_precedence(v_prev) > Int{0})) || (v_prev == (String("=")))) || (v_prev == (String(",")))) || (v_prev == (String("|>"))))) {
return true;
}
return ((((((((((v_prev == (String("return"))) || (v_prev == (String("if")))) || (v_prev == (String("for")))) || (v_prev == (String("in")))) || (v_prev == (String("not")))) || (v_prev == (String("let")))) || (v_prev == (String("var")))) || (v_prev == (String("const")))) || (v_prev == (String("match")))) || (v_prev == (String("try"))));
}
return true;
}
static auto named_fmt_prefix(auto p) { static_assert(decltype(p)::template valid<"","prev","word">()); return f_fmt_prefix(p.template first<"prev">(), p.template take<"word">()); } static auto f_fmt_prefix(const String& v_prev, const String& v_word) -> bool { CallDepth bija_depth;
if ((v_word == (String("~")))) {
return true;
}
if ((v_word != (String("-")))) {
return false;
}
return ((((((((v_prev == (String(""))) || f_has((String("([{,=?:")),v_prev)) || (v_prev == (String("return")))) || (v_prev == (String("if")))) || (v_prev == (String("in")))) || (v_prev == (String("not")))) || (v_prev == (String("try")))) || (f_precedence(v_prev) > Int{0}));
}
static auto named_fmt_token(auto p) { static_assert(decltype(p)::template valid<"","s","pos">()); return f_fmt_token(p.template first<"s">(), p.template take<"pos">()); } static auto f_fmt_token(const String& v_s, const Int& v_pos) -> String { CallDepth bija_depth;
auto own_first = f_ch(v_s,v_pos); auto& v_first = read_binding(own_first);
auto own_second = f_ch(v_s,(v_pos + Int{1})); auto& v_second = read_binding(own_second);
if ((((f_has((String("<>.*")),v_first) && (v_second == v_first)) || ((v_first == (String("|"))) && (v_second == (String(">"))))) || (f_has((String("<>=!+-*/%")),v_first) && (v_second == (String("=")))))) {
return (String("") + text(v_first) + String("") + text(v_second) + String(""));
}
auto own_name = f_letter(v_first); auto& v_name = read_binding(own_name);
if ((bija_not(v_name) && bija_not(f_digit(v_first)))) {
return text(v_first);
}
String own_word = text(v_first); auto& v_word = own_word;
auto own_i = (v_pos + Int{1}); auto& v_i = own_i;
for (;;) {
auto own_c = f_ch(v_s,v_i); auto& v_c = read_binding(own_c);
if ((bija_not(f_digit(v_c)) && bija_not((v_name && f_letter(v_c))))) {
break;
}
v_word = (String("") + text(v_word) + String("") + text(v_c) + String(""));
v_i += Int{1};
}
return std::move(own_word);
}
static auto named_fmt_definition(auto p) { static_assert(decltype(p)::template valid<"","word">()); return f_fmt_definition(p.template first<"word">()); } static auto f_fmt_definition(const String& v_word) -> bool { CallDepth bija_depth;
return (((((v_word == (String("pub"))) || (v_word == (String("fn")))) || (v_word == (String("enum")))) || (v_word == (String("struct")))) || (v_word == (String("interface"))));
}
static auto named_remove_level(auto p) { static_assert(decltype(p)::template valid<"","text">()); return f_remove_level(p.template first<"text">()); } static auto f_remove_level(const String& v_text) -> String { CallDepth bija_depth;
String own_result = (String("")); auto& v_result = own_result;
auto own_i = Int{1}; auto& v_i = own_i;
while ((v_i < char_count(v_text))) {
auto own_part = f_ch(v_text,v_i); auto& v_part = read_binding(own_part);
v_result = (String("") + text(v_result) + String("") + text(v_part) + String(""));
v_i += Int{1};
}
return std::move(own_result);
}
static auto named_fmt_pass(auto p) { static_assert(decltype(p)::template valid<"","lines","trace","prepare">()); return f_fmt_pass(p.template first<"lines">(), p.template take<"trace">(), p.template take<"prepare">()); } static auto f_fmt_pass(const Vec<String>& v_lines, const bool& v_trace, const bool& v_prepare) -> Result<Vec<String>, String> { CallDepth bija_depth;
Vec<String> own_output = {}; auto& v_output = own_output;
auto own_comments = Int{0}; auto& v_comments = own_comments;
String own_quote = (String("")); auto& v_quote = own_quote;
auto own_spaces = Int{0}; auto& v_spaces = own_spaces;
auto own_after_end = false; auto& v_after_end = own_after_end;
Vec<String> own_brackets = {}; auto& v_brackets = own_brackets;
Vec<Int> own_levels = {}; auto& v_levels = own_levels;
auto own_signature = false; auto& v_signature = own_signature;
auto own_continuation = false; auto& v_continuation = own_continuation;
auto own_number = Int{0}; auto& v_number = own_number;
Vec<Int> own_parents = {}; auto& v_parents = own_parents;
Vec<bool> own_selections = {}; auto& v_selections = own_selections;
auto own_next_depth = Int{0}; auto& v_next_depth = own_next_depth;
String own_head = (String("")); auto& v_head = own_head;
auto own_base = Int{0}; auto& v_base = own_base;
Vec<Int> own_adjustable = {}; auto& v_adjustable = own_adjustable;
for (const auto v_s : snapshot(v_lines)) {
v_number += Int{1};
auto own_width = char_count(v_s); auto& v_width = read_binding(own_width);
auto own_i = Int{0}; auto& v_i = own_i;
String own_line = (String("")); auto& v_line = own_line;
String own_gap = (String("")); auto& v_gap = own_gap;
String own_prev = (String("")); auto& v_prev = own_prev;
auto own_prefix = false; auto& v_prefix = own_prefix;
auto own_choice = false; auto& v_choice = own_choice;
auto own_comment_gap = (v_comments > Int{0}); auto& v_comment_gap = own_comment_gap;
auto own_started = ((v_quote != (String(""))) || v_comment_gap); auto& v_started = own_started;
auto own_depth = v_next_depth; auto& v_depth = own_depth;
auto own_protected = v_started; auto& v_protected = read_binding(own_protected);
if (bija_not(v_started)) {
while (((f_ch(v_s,v_i) == (String(" "))) || (f_ch(v_s,v_i) == (String("\t"))))) {
v_i += Int{1};
}
if ((bija_length(v_levels) > Int{0})) {
v_depth = (v_levels.at((bija_length(v_levels) - Int{1})) + Int{1});
}
if ((bija_not(v_continuation) && (bija_length(v_brackets) == Int{0}))) {
v_signature = false;
}
}
auto own_initial = v_i; auto& v_initial = own_initial;
while ((v_i < v_width)) {
auto own_c = f_ch(v_s,v_i); auto& v_c = read_binding(own_c);
auto own_next = f_ch(v_s,(v_i + Int{1})); auto& v_next = read_binding(own_next);
if ((v_quote == (String("")))) {
if (((v_c == (String("/"))) && (v_next == (String("*"))))) {
v_comments += Int{1};
v_comment_gap = true;
v_line = (String("") + text(v_line) + String("") + text(v_gap) + String("/*"));
v_gap = (String(""));
v_i += Int{2};
continue;
}
if ((v_comments > Int{0})) {
if (((v_c == (String("*"))) && (v_next == (String("/"))))) {
v_comments -= Int{1};
v_line = (String("") + text(v_line) + String("*/"));
v_i += Int{2};
continue;
}
v_line = (String("") + text(v_line) + String("") + text(v_c) + String(""));
v_i += Int{1};
continue;
}
if (((v_c == (String("/"))) && (v_next == (String("/"))))) {
v_line = (String("") + text(v_line) + String("") + text(v_gap) + String(""));
while ((v_i < v_width)) {
auto own_part = f_ch(v_s,v_i); auto& v_part = read_binding(own_part);
v_line = (String("") + text(v_line) + String("") + text(v_part) + String(""));
v_i += Int{1};
}
v_comment_gap = true;
break;
}
if (((v_c == (String(" "))) || (v_c == (String("\t"))))) {
v_gap = (String("") + text(v_gap) + String("") + text(v_c) + String(""));
v_i += Int{1};
continue;
}
}
auto own_continuing = (v_quote != (String(""))); auto& v_continuing = read_binding(own_continuing);
String own_word = (String("")); auto& v_word = own_word;
if ((bija_not(v_continuing) && f_has((String("\"'`")),v_c))) {
v_quote = text(v_c);
if ((((v_c == (String("\""))) && (v_next == v_c)) && (f_ch(v_s,(v_i + Int{2})) == v_c))) {
v_quote = (String("\"\"\""));
}
v_word = text(v_quote);
v_i += char_count(v_quote);
}
if ((v_quote != (String("")))) {
while ((v_i < v_width)) {
auto own_part = f_ch(v_s,v_i); auto& v_part = read_binding(own_part);
v_i += Int{1};
v_word = (String("") + text(v_word) + String("") + text(v_part) + String(""));
if (((v_part == (String("\\"))) && (v_quote != (String("`"))))) {
auto own_escaped = f_ch(v_s,v_i); auto& v_escaped = read_binding(own_escaped);
v_word = (String("") + text(v_word) + String("") + text(v_escaped) + String(""));
v_i += Int{1};
continue;
}
if ((v_part == v_quote)) {
v_quote = (String(""));
break;
}
if (((((v_quote == (String("\"\"\""))) && (v_part == (String("\"")))) && (f_ch(v_s,v_i) == v_part)) && (f_ch(v_s,(v_i + Int{1})) == v_part))) {
v_word = (String("") + text(v_word) + String("\"\""));
v_i += Int{2};
v_quote = (String(""));
break;
}
}
if (((v_quote == (String("\""))) || (v_quote == (String("'"))))) {
return Err{(String("E_STRING line ") + text(v_number) + String(""))};
}
}
if ((v_word == (String("")))) {
v_word = f_fmt_token(v_s,v_i);
v_i += char_count(v_word);
}
if (bija_not(v_started)) {
if ((bija_length(v_levels) > Int{0})) {
if (((v_word == (String(")"))) || (v_word == (String("]"))))) {
v_depth -= Int{1};
}
if ((v_continuation || (v_word == (String("|>"))))) {
v_depth += Int{1};
}
}
if ((bija_length(v_levels) == Int{0})) {
if ((v_continuation || (v_word == (String("|>"))))) {
v_depth = (v_base + Int{1});
}
if ((bija_not(v_continuation) && (v_word != (String("|>"))))) {
v_head = text(v_word);
if (((v_word == (String("."))) && (bija_length(v_parents) > Int{0}))) {
v_depth = v_parents.at((bija_length(v_parents) - Int{1}));
v_parents.pop();
v_selections.pop();
v_next_depth = v_depth;
}
v_base = v_depth;
v_adjustable = {};
}
}
if (((((bija_not(v_prepare) && v_after_end) && (v_depth == Int{0})) && f_fmt_definition(v_word)) && bija_not(v_comment_gap))) {
v_spaces = Int{1};
}
if (((v_word == (String("fn"))) || (v_word == (String("pub"))))) {
v_signature = true;
}
v_started = true;
}
if (((v_word == (String("("))) || (v_word == (String("["))))) {
v_brackets.push(text(v_word));
v_levels.push(v_depth);
}
if (((v_word == (String(")"))) || (v_word == (String("]"))))) {
{ auto matched = v_brackets.pop();
if (matched.is_None()) {
return Err{(String("E_SYNTAX line ") + text(v_number) + String(""))};
} else if (matched.is_Some()) { auto own_open = matched.get_Some(); const auto& v_open = own_open;
v_levels.pop();
if (((v_open == (String("("))) != (v_word == (String(")"))))) {
return Err{(String("E_SYNTAX line ") + text(v_number) + String(""))};
}
} else { trap("incomplete match"); } }
}
if (v_comment_gap) {
v_line = (String("") + text(v_line) + String("") + text(v_gap) + String(""));
}
auto own_suffix = (((v_word == (String("!"))) || (v_word == (String("#")))) || ((v_word == (String("&"))) && f_read_suffix(v_s,v_i,v_signature))); auto& v_suffix = read_binding(own_suffix);
if ((((bija_not(v_comment_gap) && bija_not(v_continuing)) && bija_not(v_suffix)) && ((v_choice && (v_word == (String(":")))) || f_fmt_space(v_prev,v_word,v_prefix,v_signature)))) {
v_line = (String("") + text(v_line) + String(" "));
}
if (((v_word == (String("?"))) || (v_word == (String(":"))))) {
v_choice = (v_word == (String("?")));
}
v_prefix = f_fmt_prefix(v_prev,v_word);
v_line = (String("") + text(v_line) + String("") + text(v_word) + String(""));
if (v_trace) {
auto own_size = char_count(v_word); auto& v_size = read_binding(own_size);
v_output.push((String("") + text(v_size) + String(":") + text(v_word) + String("")));
}
v_prev = text(v_word);
v_gap = (String(""));
v_comment_gap = false;
}
if (((v_prev == (String(":"))) && (bija_length(v_brackets) == Int{0}))) {
auto own_branch = ((bija_length(v_selections) > Int{0}) && v_selections.at((bija_length(v_selections) - Int{1}))); auto& v_branch = read_binding(own_branch);
auto own_arm = (((((v_branch && (v_head != (String("if")))) && (v_head != (String("for")))) && (v_head != (String("when")))) && (v_head != (String("match")))) && (v_head != (String("unsafe")))); auto& v_arm = read_binding(own_arm);
if (v_arm) {
auto own_parent = v_parents.at((bija_length(v_parents) - Int{1})); auto& v_parent = read_binding(own_parent);
if ((v_base > (v_parent + Int{1}))) {
v_depth -= Int{1};
for (const auto v_index : snapshot(v_adjustable)) {
auto own_shorter = f_remove_level(v_output.at(v_index)); auto& v_shorter = read_binding(own_shorter);
v_output.update(v_index, std::move(own_shorter));
}
}
v_next_depth = (v_parent + Int{2});
}
if (bija_not(v_arm)) {
v_parents.push(v_base);
v_selections.push(((v_head == (String("match"))) || (v_head == (String("when")))));
v_next_depth = (v_base + Int{1});
}
}
if ((v_depth > Int{128})) {
return Err{(String("E_FORMAT"))};
}
if (((bija_not(v_started) && bija_not(v_comment_gap)) && bija_not(v_prepare))) {
v_spaces += Int{1};
continue;
}
if (bija_not(v_trace)) {
while ((v_spaces > Int{0})) {
v_output.push((String("")));
v_spaces -= Int{1};
}
if (v_prepare) {
v_line = (String(""));
while ((v_initial < v_width)) {
auto own_part = f_ch(v_s,v_initial); auto& v_part = read_binding(own_part);
v_line = (String("") + text(v_line) + String("") + text(v_part) + String(""));
v_initial += Int{1};
}
}
if ((bija_not(v_protected) && (v_line != (String(""))))) {
v_adjustable.push(bija_length(v_output));
for (const auto v_k : snapshot(f_range(Int{1},v_depth))) {
v_line = (String("\t") + text(v_line) + String(""));
}
}
v_output.push(std::move(own_line));
}
if ((v_prev != (String("")))) {
v_continuation = (((f_precedence(v_prev) > Int{0}) && (v_prev != (String("as")))) && bija_not((v_signature && (v_prev == (String("&"))))));
if ((v_prev == (String("|>")))) {
return Err{(String("E_PIPE line ") + text(v_number) + String(""))};
}
}
v_after_end = (((v_depth == Int{0}) && (v_prev == (String(".")))) && bija_not(v_comment_gap));
}
if ((v_quote != (String("")))) {
return Err{(String("E_STRING line ") + text(v_number) + String(""))};
}
if ((v_comments != Int{0})) {
return Err{(String("E_COMMENT line ") + text(v_number) + String(""))};
}
if (((bija_length(v_brackets) != Int{0}) || v_continuation)) {
return Err{(String("E_SYNTAX line ") + text(v_number) + String(""))};
}
return Ok{std::move(own_output)};
}
static auto f_format_file() -> Result<Vec<String>, String> { CallDepth bija_depth;
auto own_physical = ({ auto checked = f_source_lines(); if (checked.is_Err()) return Err{checked.get_Err()}; checked.get_Ok(); }); auto& v_physical = read_binding(own_physical);
Vec<String> own_input = {}; auto& v_input = own_input;
for (const auto v_row : snapshot(v_physical)) {
for (const auto v_part : snapshot(bija_split(v_row, (String("\r"))))) {
v_input.push(text(v_part));
}
}
auto own_formatted = ({ auto checked = f_fmt_pass(v_input,false,false); if (checked.is_Err()) return Err{checked.get_Err()}; checked.get_Ok(); }); auto& v_formatted = read_binding(own_formatted);
auto own_before = ({ auto checked = f_fmt_pass(v_input,true,false); if (checked.is_Err()) return Err{checked.get_Err()}; checked.get_Ok(); }); auto& v_before = read_binding(own_before);
auto own_after = ({ auto checked = f_fmt_pass(v_formatted,true,false); if (checked.is_Err()) return Err{checked.get_Err()}; checked.get_Ok(); }); auto& v_after = read_binding(own_after);
if ((bija_length(v_before) != bija_length(v_after))) {
return Err{(String("E_FORMAT"))};
}
auto own_i = Int{0}; auto& v_i = own_i;
while ((v_i < bija_length(v_before))) {
if ((v_before.at(v_i) != v_after.at(v_i))) {
return Err{(String("E_FORMAT"))};
}
v_i += Int{1};
}
return Ok{std::move(own_formatted)};
}
static auto f_emit_format() -> void { CallDepth bija_depth;
{ auto matched = f_format_file();
if (matched.is_Ok()) { auto own_lines = matched.get_Ok(); const auto& v_lines = own_lines;
f_print((String("OK")));
for (const auto v_line : snapshot(v_lines)) {
f_print(v_line);
}
} else if (matched.is_Err()) { auto own_reason = matched.get_Err(); const auto& v_reason = own_reason;
f_print(v_reason);
} else { trap("incomplete match"); } }
}
static auto f_main() -> void { CallDepth bija_depth;
if (bija_contains(f_args(), (String("--fmt")))) {
f_emit_format();
return;
}
{ auto matched = f_translate();
if (matched.is_Ok()) { auto own_line = matched.get_Ok(); const auto& v_line = own_line;
if ((v_line != Int{0})) {
f_print((String("#error E_SYNTAX ") + text(v_line) + String(" 1 構文、ブロックの終端を確認してください")));
}
} else if (matched.is_Err()) { auto own_reason = matched.get_Err(); const auto& v_reason = own_reason;
f_print((String("#error E_INPUT 1 1 UTF-8 のソースを読み取れません")));
} else { trap("incomplete match"); } }
}
};
int main(int argc, char **argv) { try { bija_args(argc,argv); Program{}.f_main(); }
catch (const std::exception& e) { std::cerr << e.what() << '\n'; return 1; } }
