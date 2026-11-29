" Vim syntax file
" Language: Aryan
" Maintainer: Aryan (https://github.com/AryanM24/aryan)
" License: MIT

if exists("b:current_syntax")
 finish
endif

syn keyword aryanTodo contained TODO FIXME XXX NOTE
syn match aryanComment "#.*$" contains=aryanTodo,@Spell

syn keyword aryanDeclaration spell fn summon brew critter
syn keyword aryanConditional perhaps otherwise if else elif peek
syn keyword aryanRepeat spin chant while for repeat times bail break skip continue
syn keyword aryanFlow yeet return oops try
syn keyword aryanOperatorWord and or not in is to
syn keyword aryanBoolean yep nope true false
syn keyword aryanNothing nothing
syn keyword aryanType int float bool str

" Types: Capitalized names (critters)
syn match aryanTypeName "\<[A-Z][A-Za-z0-9_]*\>"

" Function definitions and calls
syn match aryanFuncCall "\<[A-Za-z_][A-Za-z0-9_]*\ze\s*("
syn match aryanFuncDef "\<spell\s\+\zs[A-Za-z_][A-Za-z0-9_]*"
syn match aryanCritterDef "\<critter\s\+\zs[A-Z][A-Za-z0-9_]*"

" Builtins
syn keyword aryanBuiltin shout say print ask whisper str to_json parse_int parse_float to_float to_int
syn keyword aryanBuiltin is_number type_of abs sqrt floor ceil round log log10 exp sin cos
syn keyword aryanBuiltin tan even odd pow min max clamp gcd lcm pi random random_int seed
syn keyword aryanBuiltin len upper lower trim split words lines chars join contains
syn keyword aryanBuiltin starts_with ends_with replace find repeat reverse pad_left
syn keyword aryanBuiltin pad_right ord chr fixed push pop clear get first last map filter
syn keyword aryanBuiltin select reject reduce fold scan each any all count sort sort_desc
syn keyword aryanBuiltin sort_by sort_by_desc unique take drop flatten chunk zip_with
syn keyword aryanBuiltin index_of range fill linspace nest nest_list tally group_by sum
syn keyword aryanBuiltin product mean median stddev variance percentile argmin argmax
syn keyword aryanBuiltin cumsum diff normalize dot keys values has remove read_file
syn keyword aryanBuiltin write_file append_file read_lines read_csv parse_csv to_csv table
syn keyword aryanBuiltin bars exists input args env exit now clock sleep
syn keyword aryanJoke Tatted fr no_cap skill_issue bruh mid sigma goat flop highkey lowkey based unbased sus cook vibe_check mog yap aura bet ratio touch_grass its_giving

" Numbers
syn match aryanNumber "\<\d[0-9_]*\>"
syn match aryanNumber "\<0[xX][0-9A-Fa-f_]\+\>"
syn match aryanNumber "\<0[bB][01_]\+\>"
syn match aryanFloat "\<\d[0-9_]*\.\d[0-9_]*\%([eE][+-]\=\d\+\)\=\>"
syn match aryanFloat "\<\d[0-9_]*[eE][+-]\=\d\+\>"

" Strings with interpolation
syn match aryanEscape contained "\\\%([nrt0\\\"'{}]\|x\x\x\|u{\x\+}\)"
syn region aryanInterp contained matchgroup=aryanInterpDelim start="{" end="}" contains=@aryanExpr,aryanInterpNested
syn region aryanInterpNested contained transparent start="{" end="}" contains=@aryanExpr,aryanInterpNested
syn region aryanString start=+"+ skip=+\\\\\|\\"+ end=+"+ contains=aryanEscape,aryanInterp,@Spell

" Operators
syn match aryanPipe "|>"
syn match aryanOperator "??\|++\|:=\|\.\.=\|\.\.\|=>\|->\|==\|!=\|<=\|>=\|[-+*/%^]=\="
syn match aryanOperator "[<>=?]"
syn match aryanPlaceholder "\<_\>"
syn match aryanLambda "|\ze[^|>]*|" 
syn match aryanLambda "\%(|[^|>]*\)\@<=|"

syn cluster aryanExpr contains=aryanString,aryanNumber,aryanFloat,aryanBoolean,aryanNothing,aryanType,aryanTypeName,aryanBuiltin,aryanJoke,aryanFuncCall,aryanOperator,aryanPipe,aryanPlaceholder,aryanOperatorWord

hi def link aryanTodo Todo
hi def link aryanComment Comment
hi def link aryanDeclaration Keyword
hi def link aryanConditional Conditional
hi def link aryanRepeat Repeat
hi def link aryanFlow Statement
hi def link aryanOperatorWord Operator
hi def link aryanBoolean Boolean
hi def link aryanNothing Constant
hi def link aryanType Type
hi def link aryanTypeName Type
hi def link aryanFuncCall Function
hi def link aryanFuncDef Function
hi def link aryanCritterDef Type
hi def link aryanBuiltin Function
hi def link aryanJoke Special
hi def link aryanNumber Number
hi def link aryanFloat Float
hi def link aryanString String
hi def link aryanEscape SpecialChar
hi def link aryanInterpDelim Delimiter
hi def link aryanOperator Operator
hi def link aryanPipe Operator
hi def link aryanLambda Delimiter
hi def link aryanPlaceholder Special

let b:current_syntax = "aryan"
