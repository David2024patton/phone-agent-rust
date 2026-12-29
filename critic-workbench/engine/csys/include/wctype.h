#pragma once
typedef unsigned wint_t;
typedef long wctype_t;
static inline int iswspace(wint_t c){ return c==' '||c=='\t'||c=='\n'||c=='\v'||c=='\f'||c=='\r'; }
static inline int iswalpha(wint_t c){ return (c>='a'&&c<='z')||(c>='A'&&c<='Z'); }
static inline int iswdigit(wint_t c){ return c>='0'&&c<='9'; }
static inline int iswalnum(wint_t c){ return iswalpha(c)||iswdigit(c); }
static inline int iswupper(wint_t c){ return c>='A'&&c<='Z'; }
static inline int iswlower(wint_t c){ return c>='a'&&c<='z'; }
static inline wint_t towupper(wint_t c){ return iswlower(c)?c-32:c; }
static inline wint_t towlower(wint_t c){ return iswupper(c)?c+32:c; }
