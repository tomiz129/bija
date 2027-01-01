" Use :source tools/vim/bija.vim in Vim 9.1. Never run a program on file open.
if !has('textprop')
  echoerr 'Bija requires Vim with +textprop'
  finish
endif
highlight default BijaHint ctermfg=DarkGray guifg=#888888
if empty(prop_type_get('BijaBorrow'))
  call prop_type_add('BijaBorrow', {'highlight': 'BijaHint'})
endif

function! s:Clear() abort
  if exists('b:bija_hint_tick')
    call prop_remove({'type':'BijaBorrow', 'all':1}, 1, line('$'))
    unlet b:bija_hint_tick
  endif
endfunction

function! s:Run(action) abort
  let source = expand('%:p')
  let driver = get(g:, 'bija_native_driver', '')
  if a:action ==# 'borrows' && !empty(driver)
    let result = systemlist('sh ' . shellescape(driver) . ' borrows --stdin ' . shellescape(source), getline(1, '$'))
  elseif a:action ==# 'fmt' && !empty(driver)
    if !&modifiable || &binary
      echoerr 'BijaFormat requires an editable text buffer'
      return
    endif
    let result = systemlist('sh ' . shellescape(driver) . ' fmt -', getline(1, '$'))
  else
    if &modified || !filereadable(source)
      echoerr 'Save the Bija source file first'
      return
    endif
    let compiler = get(g:, 'bija_compiler', 'bija')
    let result = systemlist(shellescape(compiler) . ' ' . a:action . ' ' . shellescape(source))
  endif
  if v:shell_error
    echoerr join(result, "\n")
    return
  endif
  call s:Clear()
  if a:action ==# 'fmt'
    if result ==# getline(1, '$') | return | endif
    let view = winsaveview()
    call setline(1, empty(result) ? [''] : result)
    if line('$') > max([1, len(result)])
      undojoin
      call deletebufline('%', max([1, len(result)])+1, '$')
    endif
    call winrestview(view)
    return
  endif
  let seen = {}
  for item in result
    if stridx(item, source . ':') != 0 | continue | endif
    let parts = matchlist(strpart(item, strlen(source)+1), '^\(\d\+\):\d\+ .\{-}  \(from .\{-}\) (.*)$')
    if empty(parts) | continue | endif
    let lnum = str2nr(parts[1])
    if getline(lnum) =~# '\<from\>' | continue | endif
    let key = string(lnum) . ':' . parts[2]
    if has_key(seen, key) | continue | endif
    let seen[key] = 1
    call prop_add(lnum, 0, {'type':'BijaBorrow', 'text':'  ' . parts[2]})
  endfor
  let b:bija_hint_tick = b:changedtick
endfunction

function! s:Setup() abort
  setlocal noexpandtab tabstop=4 shiftwidth=4 softtabstop=4
  command! -buffer BijaBorrows call <SID>Run('borrows')
  command! -buffer BijaFormat call <SID>Run('fmt')
  command! -buffer BijaClear call <SID>Clear()
  if exists('b:current_syntax') | return | endif
  let b:current_syntax = 'bija'
  syntax keyword bijaKeyword unsafe interface pub fn return if when default match for in break continue defer try from import alias struct enum const let var as
  syntax keyword bijaOperator and or not
  syntax keyword bijaConstant true false Some None Ok Err
  syntax match bijaType /\<[A-Z][A-Za-z0-9_]*\>/
  syntax match bijaNumber /\<\d\+\>/
  syntax match bijaMark /[!#&]\||>\|\*\*\|\.\./
  syntax match bijaEnd /^\s*\.\ze\s*\%(\/\/.*\)\?$/
  syntax match bijaFunction /\<[a-z_][A-Za-z0-9_]*\ze\s*[({]/
  syntax match bijaInterpolation /\$[{][^}]*}/ contained
  syntax match bijaComment +//.*+
  syntax region bijaBlock start=+/\*+ end=+\*/+ contains=bijaBlock
  syntax region bijaString start=+"+ skip=+\\.+ end=+"+ contains=bijaInterpolation
  syntax region bijaString start=+`+ end=+`+
  syntax region bijaString start=+'+ skip=+\\.+ end=+'+
  syntax region bijaString start=+"""+ skip=+\\.+ end=+"""+ contains=bijaInterpolation
  highlight default link bijaKeyword Keyword
  highlight default link bijaOperator Operator
  highlight default link bijaType Type
  highlight default link bijaMark Special
  highlight default link bijaInterpolation Special
  highlight default link bijaFunction Function
  highlight default link bijaEnd Keyword
  highlight default link bijaNumber Number
  highlight default link bijaConstant Constant
  highlight default link bijaComment Comment
  highlight default link bijaBlock Comment
  highlight default link bijaString String
endfunction

augroup BijaLanguage
  autocmd!
  autocmd BufRead,BufNewFile *.bija call <SID>Setup()
  autocmd TextChanged,TextChangedI,BufReadPre *.bija if get(b:, 'bija_hint_tick', b:changedtick) != b:changedtick | call <SID>Clear() | endif
augroup END
if expand('%:e') ==# 'bija'
  call s:Setup()
endif
