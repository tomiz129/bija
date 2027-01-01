set nomore
let g:bija_compiler = $BIJA_COMPILER
source tools/vim/bija.vim
edit examples/longer.bija
let original = getline(1, '$')
BijaBorrows
call assert_equal('BijaBorrow', prop_list(1)[0].type)
call assert_equal(original, getline(1, '$'))
call assert_false(&modified)
BijaClear
call assert_equal([], prop_list(1))
call assert_equal('bijaKeyword', synIDattr(synID(1,1,1), 'name'))
edit examples/status.bija
let arm = search('^\s*default:', 'w')
call assert_true(arm > 0)
call assert_equal('bijaKeyword', synIDattr(synID(arm, match(getline(arm), 'default') + 1, 1), 'name'))
let path = tempname() . ' demo.bija'
call writefile(['let x=2+3','print(x)','',''],path)
try
  execute 'edit ' . fnameescape(path)
  BijaFormat
  call assert_equal(['let x = 2 + 3','print(x)'],getline(1, '$'))
  call assert_true(&modified)
  call assert_equal('let x=2+3', readfile(path)[0])
  if !empty($BIJA_NATIVE_DRIVER)
    let g:bija_native_driver = $BIJA_NATIVE_DRIVER
    call setline(1, ['fn select(a String, b String) String&:', "\treturn b", '.'])
    BijaBorrows
    call assert_equal('BijaBorrow', prop_list(1)[0].type)
    call assert_true(&modified)
    BijaClear
    call deletebufline('%', 3)
    call setline(1, ['let x=42+1', 'print(x)'])
    BijaFormat
    call assert_equal(['let x = 42 + 1', 'print(x)'], getline(1, '$'))
    call assert_equal('let x=2+3', readfile(path)[0])
    call setline(1, 'let x = (')
    silent! BijaFormat
    call assert_equal('let x = (', getline(1))
    call assert_true(&modified)
  endif
finally
  call delete(path)
endtry
if !empty(v:errors)
  for msg in v:errors | echomsg msg | endfor
  cquit
endif
qa!
