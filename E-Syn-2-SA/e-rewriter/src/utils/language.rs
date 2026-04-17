use egg::*;
use serde::{Deserialize, Serialize};
//use crate::{Analysis, EClass, EGraph, Id, Language, RecExpr};
define_language! {
    #[derive(Serialize, Deserialize)]
    pub enum Prop {
        Bool(bool),
        "*" = And([Id; 2]),
        "!" = Not(Id),
        "+" = Or([Id; 2]),
        "->" = Implies([Id; 2]),
        "let" = Let([Id; 2]),
        "&" = Concat([Id; 2]),
        "root"= Rooting([Id; 2]),
        Symbol(Symbol),
        // 【新增】APX 节点
        // child[0] = real substitute
        // child[1] = unique tag symbol
        "apx" = Apx([Id; 2]),
        "apx_not" = ApxNot([Id; 2]),
    }
}

//type EGraph = egg::EGraph<Prop, ConstantFold>;

// #[derive(Default)]
// pub struct ConstantFold;
// impl Analysis<Prop> for ConstantFold {
//     type Data = Option<(bool, PatternAst<Prop>)>;
//     fn merge(&mut self, to: &mut Self::Data, from: Self::Data) -> DidMerge {
//         merge_option(to, from, |a, b| {
//             assert_eq!(a.0, b.0, "Merged non-equal constants");
//             DidMerge(false, false)
//         })
//     }
//     fn make(egraph: &egg::EGraph<Prop, ConstantFold>, enode: &Prop) -> Self::Data {
//         let x = |i: &Id| egraph[*i].data.as_ref().map(|c| c.0);
//         let result = match enode {
//             Prop::Let([a, b]) => Some((
//                 x(a) == x(b),
//                 format!("(let {} {})", x(a)?, x(b)?).parse().unwrap(),
//             )),
//             Prop::Bool(c) => Some((*c, c.to_string().parse().unwrap())),
//             Prop::And([a, b]) => Some((
//                 x(a)? && x(b)?,
//                 format!("(* {} {})", x(a)?, x(b)?).parse().unwrap(),
//             )),
//             Prop::Not(a) => Some((!x(a)?, format!("(not {})", x(a)?).parse().unwrap())),
//             Prop::Or([a, b]) => Some((
//                 x(a)? || x(b)?,
//                 format!("(+ {} {})", x(a)?, x(b)?).parse().unwrap(),
//             )),
//             Prop::Implies([a, b]) => Some((
//                 !x(a)? || x(b)?,
//                 format!("(-> {} {})", x(a)?, x(b)?).parse().unwrap(),
//             )),
//             Prop::Concat([a, b]) => Some((
//                 x(a)? > x(b)?,
//                 format!("(& {} {})", x(a)?, x(b)?).parse().unwrap(),
//             )),
//             Prop::Symbol(_) => None,
//         };
//         //println!("Make: {:?} -> {:?}", enode, result);
//         result
//     }
//     fn modify(egraph: &mut egg::EGraph<Prop, ConstantFold>, id: Id) {
//         if let Some(c) = egraph[id].data.clone() {
//             egraph.union_instantiations(
//                 &c.1,
//                 &c.0.to_string().parse().unwrap(),
//                 &Default::default(),
//                 "analysis".to_string(),
//             );
//         }
//     }
// }

pub fn make_rules() -> Vec<Rewrite<Prop, ()>> {
    let mut rws: Vec<Rewrite<Prop, ()>> = vec![
        // ============================================================
        // 1. 基础代数 (必须保留)
        // ============================================================
        rewrite!("null-element1"; "(* ?b 0)" => "0"),
        rewrite!("null-element2"; "(+ ?b 1)" => "1"),
        rewrite!("identity1"; "(* ?b 1)" => "?b"),
        rewrite!("identity2"; "(+ ?b 0)" => "?b"),
        rewrite!("idempotency1"; "(* ?b ?b)" => "?b"),
        rewrite!("idempotency2"; "(+ ?b ?b)" => "?b"),
        rewrite!("complements1"; "(* ?b (! ?b))" => "0"),
        rewrite!("complements2"; "(+ ?b (! ?b))" => "1"),
        rewrite!("involution1"; "(! (! ?b))" => "?b"),
        // ============================================================
        // 2. 吸收与归结 (优化捷径)
        // ============================================================
        // 覆盖律：虽然能推导，但作为捷径非常高效，建议保留
        rewrite!("covering1"; "(* ?b (+ ?b ?c))" => "?b"),
        rewrite!("covering2"; "(+ ?b (* ?b ?c))" => "?b"),
        // [关键新增] 归结律 (Resolution)
        // 作用：快速消除多余变量，比如 a + !ab -> a + b
        rewrite!("resolution1"; "(+ ?a (* (! ?a) ?b))" => "(+ ?a ?b)"),
        rewrite!("resolution_dual"; "(* ?a (+ (! ?a) ?b))" => "(* ?a ?b)"),
        // ============================================================
        // 3. 分配律 (核心引擎 - 必须双向)
        // ============================================================
        // 方向 1: 提取公因式 (合并节点，变小)
        rewrite!("dist-factor-1"; "(+ (* ?b ?c) (* ?b ?d))" => "(* ?b (+ ?c ?d))"),
        rewrite!("dist-factor-2"; "(+ ?b (* ?c ?d))" => "(* (+ ?b ?c) (+ ?b ?d))"), // 较少用，但为了完备性保留
        // 方向 2: 展开 (增加节点，变大) - [解决 dch 吸收的关键]
        // 允许 E-Graph 把 b(c+d) 拆开，看拆开后的项能否被其他地方复用
        rewrite!("dist-expand-1"; "(* ?b (+ ?c ?d))" => "(+ (* ?b ?c) (* ?b ?d))"),
        // 允许把 b+cd 变成 (b+c)(b+d)，dch 经常做这种操作来寻找共享
        rewrite!("dist-expand-2"; "(* (+ ?b ?c) (+ ?b ?d))" => "(+ ?b (* ?c ?d))"),
        // ============================================================
        // 4. 结构桥梁 (解决拓扑差异)
        // ============================================================
        // [关键新增] XOR 桥梁：打通 SOP 和 POS 两种形式
        // dch 优化后的电路经常在 XOR 的这两种形式间跳跃
        rewrite!("xor-bridge-sop-to-pos";
            "(+ (* (! ?a) ?b) (* ?a (! ?b)))" => "(* (+ ?a ?b) (+ (! ?a) (! ?b)))"
        ),
        rewrite!("xor-bridge-pos-to-sop";
            "(* (+ ?a ?b) (+ (! ?a) (! ?b)))" => "(+ (* (! ?a) ?b) (* ?a (! ?b)))"
        ),
        // ============================================================
        // 5. AC 与 De Morgan (规范化)
        // ============================================================
        // 交换律
        rewrite!("comm1"; "(* ?b ?c)" => "(* ?c ?b)"),
        rewrite!("comm2"; "(+ ?b ?c)" => "(+ ?c ?b)"),
        // 结合律 (为了搜索空间，通常一个方向够用，但在深度受限时两个方向更灵活)
        rewrite!("assoc1"; "(*(* ?b ?c) ?d)" => "(* ?b (* ?c ?d))"),
        rewrite!("assoc2"; "(+(+ ?b ?c) ?d)" => "(+ ?b (+ ?c ?d))"),
        // De Morgan (双向)
        // Push In (推入非门)
        rewrite!("demorgan-push-1"; "(! (* ?b ?c))" => "(+ (! ?b) (! ?c))"),
        rewrite!("demorgan-push-2"; "(! (+ ?b ?c))" => "(* (! ?b) (! ?c))"),
        // Pull Out (提出非门)
        rewrite!("demorgan-pull-1"; "(+ (! ?b) (! ?c))" => "(! (* ?b ?c))"),
        rewrite!("demorgan-pull-2"; "(* (! ?b) (! ?c))" => "(! (+ ?b ?c))"),
    ];

    rws
}
// pub fn make_rules() -> Vec<Rewrite<Prop, ()>> {
//     vec![
//         // 1. 基础代数
//         rewrite!("null-element1"; "(* ?b 0)" => "0"),
//         rewrite!("null-element2"; "(+ ?b 1)" => "1"),
//         rewrite!("identity1"; "(* ?b 1)" => "?b"),
//         rewrite!("identity2"; "(+ ?b 0)" => "?b"),
//         rewrite!("idempotency1"; "(* ?b ?b)" => "?b"),
//         rewrite!("idempotency2"; "(+ ?b ?b)" => "?b"),
//         rewrite!("complements1"; "(* ?b (! ?b))" => "0"),
//         rewrite!("complements2"; "(+ ?b (! ?b))" => "1"),
//         rewrite!("involution1"; "(! (! ?b))" => "?b"),

//         // 2. 吸收 / 归结
//         rewrite!("covering1"; "(* ?b (+ ?b ?c))" => "?b"),
//         rewrite!("covering2"; "(+ ?b (* ?b ?c))" => "?b"),
//         rewrite!("resolution1"; "(+ ?a (* (! ?a) ?b))" => "(+ ?a ?b)"),
//         rewrite!("resolution_dual"; "(* ?a (+ (! ?a) ?b))" => "(* ?a ?b)"),

//         // 3. 只保留“收缩型”分配
//         rewrite!("dist-factor-1"; "(+ (* ?b ?c) (* ?b ?d))" => "(* ?b (+ ?c ?d))"),
//         rewrite!("dist-factor-2"; "(+ ?b (* ?c ?d))" => "(* (+ ?b ?c) (+ ?b ?d))"),

//         // 4. XOR bridge 只留一个方向，先观察
//         rewrite!("xor-bridge-sop-to-pos";
//             "(+ (* (! ?a) ?b) (* ?a (! ?b)))" => "(* (+ ?a ?b) (+ (! ?a) (! ?b)))"
//         ),

//         // 5. AC
//         rewrite!("comm1"; "(* ?b ?c)" => "(* ?c ?b)"),
//         rewrite!("comm2"; "(+ ?b ?c)" => "(+ ?c ?b)"),
//         rewrite!("assoc1"; "(*(* ?b ?c) ?d)" => "(* ?b (* ?c ?d))"),
//         rewrite!("assoc2"; "(+(+ ?b ?c) ?d)" => "(+ ?b (+ ?c ?d))"),

//         // 6. De Morgan 先只 push，不 pull
//         rewrite!("demorgan-push-1"; "(! (* ?b ?c))" => "(+ (! ?b) (! ?c))"),
//         rewrite!("demorgan-push-2"; "(! (+ ?b ?c))" => "(* (! ?b) (! ?c))"),
//     ]
// }

// pub fn make_rules() -> Vec<Rewrite<Prop, ()>> {
//     vec![
//         // ============================================================
//         // 1. 基础布尔代数（AND / NOT / Const）
//         // ============================================================
//         rewrite!("and-null";      "(* ?a 0)" => "0"),
//         rewrite!("and-null-sym";  "(* 0 ?a)" => "0"),

//         rewrite!("and-id";        "(* ?a 1)" => "?a"),
//         rewrite!("and-id-sym";    "(* 1 ?a)" => "?a"),

//         rewrite!("and-idem";      "(* ?a ?a)" => "?a"),

//         rewrite!("and-compl";     "(* ?a (! ?a))" => "0"),
//         rewrite!("and-compl-sym"; "(* (! ?a) ?a)" => "0"),

//         rewrite!("not-not";       "(! (! ?a))" => "?a"),
//         rewrite!("not-0";         "(! 0)" => "1"),
//         rewrite!("not-1";         "(! 1)" => "0"),

//         // ============================================================
//         // 2. AC 规范化
//         // ============================================================
//         rewrite!("and-comm";      "(* ?a ?b)" => "(* ?b ?a)"),

//         rewrite!("and-assoc-r";   "(* (* ?a ?b) ?c)" => "(* ?a (* ?b ?c))"),
//         rewrite!("and-assoc-l";   "(* ?a (* ?b ?c))" => "(* (* ?a ?b) ?c)"),

//         // ============================================================
//         // 3. 纯 AIG 形式的“OR”相关等价
//         //    这里不用 +，统一把 OR 写成:
//         //    OR(a,b) = ! ( * (!a) (!b) )
//         // ============================================================

//         // 吸收律:
//         // a * (a OR b) = a
//         rewrite!(
//             "absorb-aig-1";
//             "(* ?a (! (* (! ?a) (! ?b))))" => "?a"
//         ),
//         rewrite!(
//             "absorb-aig-1-sym";
//             "(* (! (* (! ?a) (! ?b))) ?a)" => "?a"
//         ),

//         // 对称版本:
//         // a * (b OR a) = a
//         rewrite!(
//             "absorb-aig-2";
//             "(* ?a (! (* (! ?b) (! ?a))))" => "?a"
//         ),
//         rewrite!(
//             "absorb-aig-2-sym";
//             "(* (! (* (! ?b) (! ?a))) ?a)" => "?a"
//         ),

//         // ============================================================
//         // 4. 分配 / 提取公因式（纯 AIG 形式）
//         //
//         // ab OR ac = a (b OR c)
//         // 左边编码成:
//         // ! ( !ab * !ac )
//         // 右边编码成:
//         // a * !( !b * !c )
//         // ============================================================

//         // factor: (a*b) OR (a*c) -> a*(b OR c)
//         rewrite!(
//             "factor-aig-1";
//             "(! (* (! (* ?a ?b)) (! (* ?a ?c))))"
//             =>
//             "(* ?a (! (* (! ?b) (! ?c))))"
//         ),

//         // expand: a*(b OR c) -> (a*b) OR (a*c)
//         rewrite!(
//             "expand-aig-1";
//             "(* ?a (! (* (! ?b) (! ?c))))"
//             =>
//             "(! (* (! (* ?a ?b)) (! (* ?a ?c))))"
//         ),

//         // ============================================================
//         // 5. 对偶分配律（纯 AIG 形式）
//         //
//         // (a OR b) * (a OR c) = a OR (b*c)
//         //
//         // 左边:
//         //   ( !( !a * !b ) ) * ( !( !a * !c ) )
//         // 右边:
//         //   !( !a * !(b*c) )
//         // ============================================================

//         rewrite!(
//             "factor-aig-dual-1";
//             "(* (! (* (! ?a) (! ?b))) (! (* (! ?a) (! ?c))))"
//             =>
//             "(! (* (! ?a) (! (* ?b ?c))))"
//         ),

//         rewrite!(
//             "expand-aig-dual-1";
//             "(! (* (! ?a) (! (* ?b ?c))))"
//             =>
//             "(* (! (* (! ?a) (! ?b))) (! (* (! ?a) (! ?c))))"
//         ),

//         // ============================================================
//         // 6. 一些纯 AIG 形式下的常量化简
//         // ============================================================

//         // a OR 0 = a   ==>  !( !a * !0 ) = a   ==> !( !a * 1 ) = a
//         rewrite!(
//             "or-zero-aig";
//             "(! (* (! ?a) 1))" => "?a"
//         ),

//         // a OR 1 = 1   ==>  !( !a * !1 ) = 1   ==> !( !a * 0 ) = 1
//         rewrite!(
//             "or-one-aig";
//             "(! (* (! ?a) 0))" => "1"
//         ),

//         // a OR a = a   ==> !( !a * !a ) = a
//         rewrite!(
//             "or-idem-aig";
//             "(! (* (! ?a) (! ?a)))" => "?a"
//         ),

//         // a OR !a = 1  ==> !( !a * !!a ) = 1
//         rewrite!(
//             "or-compl-aig";
//             "(! (* (! ?a) ?a))" => "1"
//         ),

//         // ============================================================
//         // 7. AIG 形式下的 NAND / 反相规范化辅助
//         // ============================================================

//         // !(a * 0) = 1
//         rewrite!(
//             "nand-zero-1";
//             "(! (* ?a 0))" => "1"
//         ),
//         rewrite!(
//             "nand-zero-2";
//             "(! (* 0 ?a))" => "1"
//         ),

//         // !(a * 1) = !a
//         rewrite!(
//             "nand-one-1";
//             "(! (* ?a 1))" => "(! ?a)"
//         ),
//         rewrite!(
//             "nand-one-2";
//             "(! (* 1 ?a))" => "(! ?a)"
//         ),
//     ]
// }

pub fn make_old_rules() -> Vec<Rewrite<Prop, ()>> {
        let mut rws: Vec<Rewrite<Prop, ()>> = vec![
        rewrite!("null-element1"; "(* ?b 0)" => "0"),
        rewrite!("null-element2"; "(+ ?b 1)" => "1"),
        rewrite!("complements1"; "(* ?b (! ?b))" => "0"),
        rewrite!("complements2"; "(+ ?b (! ?b))" => "1"),
        rewrite!("covering1"; "(* ?b (+ ?b ?c))" => "?b"),
        rewrite!("covering2"; "(+ ?b (* ?b ?c))" => "?b"),

        rewrite!("identity1"; "(* ?b 1)" => "?b"),
        rewrite!("identity2'"; "(+ ?b 0)" => "?b"),
        rewrite!("idempotency1"; "(* ?b ?b)" => "?b"),
        rewrite!("idempotency2"; "(+ ?b ?b)" => "?b"),
        rewrite!("involution1"; "(! (! ?b))" => "?b"),


        rewrite!("combining1"; "(+ (* ?b ?c) (* ?b (! ?c)))" => "?b"),
        rewrite!("combining2"; "(* (+ ?b ?c) (+ ?b (! ?c)))" => "?b"),
        
        rewrite!("consensus1"; "(+ (+ (* ?b ?c) (* (! ?b) ?d)) (* ?c ?d))" => "(+ (* ?b ?c) (* (! ?b) ?d))"),
        rewrite!("consensus2"; "(* (* (+ ?b ?c) (+ (! ?b) ?d)) (+ ?c ?d))" => "(* (+ ?b ?c) (+ (! ?b) ?d))"),
        rewrite!("distributivity1"; "(+ (* ?b ?c) (* ?b ?d))" => "(* ?b (+ ?c ?d))"),
        rewrite!("distributivity2"; "(* (+ ?b ?c) (+ ?b ?d))" => "(+ ?b (* ?c ?d))"),
        rewrite!("distributivity3"; "(* ?a (+ ?b ?c))" => "(+ (* ?a ?b) (* ?a ?c))"),
    ];


    rws.extend(rewrite!("commutativity1"; "(* ?b ?c)" <=> "(* ?c ?b)"));
    rws.extend(rewrite!("commutativity2"; "(+ ?b ?c)" <=> "(+ ?c ?b)"));
    rws.extend(rewrite!("associativity1"; "(*(* ?b ?c) ?d)" <=> "(* ?b (* ?c ?d))"));
    rws.extend(rewrite!("associativity2"; "(+(+ ?b ?c) ?d)" <=> "(+ ?b (+ ?c ?d))"));
    rws.extend(rewrite!("de-morgan1"; "(! (* ?b ?c))" <=> "(+ (! ?b) (! ?c))"));
    rws.extend(rewrite!("de-morgan2"; "(! (+ ?b ?c))" <=> "(* (! ?b) (! ?c))"));
    rws
}



//     pub fn make_rules() -> Vec<Rewrite<Prop, ()>> {
//         let mut rws: Vec<Rewrite<Prop, ()>> = vec![
//         rewrite!("null-element1"; "(* ?b 0)" => "0"),
//         rewrite!("null-element2"; "(+ ?b 1)" => "1"),
//         rewrite!("complements1"; "(* ?b (! ?b))" => "0"),
//         rewrite!("complements2"; "(+ ?b (! ?b))" => "1"),
//         rewrite!("covering1"; "(* ?b (+ ?b ?c))" => "?b"),
//         rewrite!("covering2"; "(+ ?b (* ?b ?c))" => "?b"),

//         rewrite!("identity1"; "(* ?b 1)" => "?b"),
//         rewrite!("identity2'"; "(+ ?b 0)" => "?b"),
//         rewrite!("idempotency1"; "(* ?b ?b)" => "?b"),
//         rewrite!("idempotency2"; "(+ ?b ?b)" => "?b"),
//         rewrite!("involution1"; "(! (! ?b))" => "?b"),

//         rewrite!("combining1"; "(+ (* ?b ?c) (* ?b (! ?c)))" => "?b"),
//         rewrite!("combining2"; "(* (+ ?b ?c) (+ ?b (! ?c)))" => "?b"),

//         rewrite!("consensus1"; "(+ (+ (* ?b ?c) (* (! ?b) ?d)) (* ?c ?d))" => "(+ (* ?b ?c) (* (! ?b) ?d))"),
//         rewrite!("consensus2"; "(* (* (+ ?b ?c) (+ (! ?b) ?d)) (+ ?c ?d))" => "(* (+ ?b ?c) (+ (! ?b) ?d))"),
//         rewrite!("distributivity1"; "(+ (* ?b ?c) (* ?b ?d))" => "(* ?b (+ ?c ?d))"),
//         rewrite!("distributivity2"; "(* (+ ?b ?c) (+ ?b ?d))" => "(+ ?b (* ?c ?d))"),
//         rewrite!("distributivity3"; "(* ?a (+ ?b ?c))" => "(+ (* ?a ?b) (* ?a ?c))"),
//     ];

//     rws.extend(rewrite!("commutativity1"; "(* ?b ?c)" <=> "(* ?c ?b)"));
//     rws.extend(rewrite!("commutativity2"; "(+ ?b ?c)" <=> "(+ ?c ?b)"));
//     rws.extend(rewrite!("associativity1"; "(*(* ?b ?c) ?d)" <=> "(* ?b (* ?c ?d))"));
//     rws.extend(rewrite!("associativity2"; "(+(+ ?b ?c) ?d)" <=> "(+ ?b (+ ?c ?d))"));
//     rws.extend(rewrite!("de-morgan1"; "(! (* ?b ?c))" <=> "(+ (! ?b) (! ?c))"));
//     rws.extend(rewrite!("de-morgan2"; "(! (+ ?b ?c))" <=> "(* (! ?b) (! ?c))"));
//     rws
// }

pub fn make_rules_simplify() -> Vec<Rewrite<Prop, ()>> {
    vec![
        //version 1
        //rewrite!("a"; "(-> ?a ?b)"      =>       "(+ (! ?a) ?b)"          ),
        rewrite!("q"; "(+ ?a (! ?a))"   =>    "1"                   ),
        rewrite!("null-element1"; "(* ?b 0)" => "0"),
        rewrite!("null-element2"; "(+ ?b 1)" => "1"),
        rewrite!("complements1"; "(* ?b (! ?b))" => "0"),
        rewrite!("identity1"; "(* ?b 1)" => "?b"),
        rewrite!("identity2'"; "(+ ?b 0)" => "?b"),
        rewrite!("involution1"; "(! (! ?a))"      =>       "?a"                     ),
        rewrite!("associativity2"; "(+ ?a (+ ?b ?c))"=> "(+ (+ ?a ?b) ?c)"       ),
        rewrite!("d"; "(* ?a (+ ?b ?c))"=> "(+ (* ?a ?b) (* ?a ?c))"),
        rewrite!("e"; "(+ ?a (* ?b ?c))"=> "(* (+ ?a ?b) (+ ?a ?c))"),
        rewrite!("f"; "(+ ?a ?b)"       =>        "(+ ?b ?a)"              ),
        rewrite!("r"; "(* ?a ?b)"       =>        "(* ?b ?a)"              ),
        rewrite!("th1"; "(+ ?x (* ?x ?y))" => "?x"),
        // Theorem 2: X + !X · Y = X + Y
        rewrite!("th2"; "(+ ?x (* (! ?x) ?y))" => "(+ ?x ?y)"),
        // Theorem 3: X · Y + !X · Z + Y · Z = X · Y + !X · Z
        rewrite!("th3"; "(+ (* ?x ?y) (+ (* (! ?x) ?z) (* ?y ?z)))" => "(+ (* ?x ?y) (* (! ?x) ?z))"),
        // Theorem 4: X(X + Y) = X
        rewrite!("th4"; "(* ?x (+ ?x ?y))" => "?x"),
        // Theorem 5: X(!X + Y) = X · Y
        rewrite!("th5"; "(* ?x (+ (! ?x) ?y))" => "(* ?x ?y)"),
        // Theorem 6: (X + Y)(X + !Y) = X
        rewrite!("th6"; "(* (+ ?x ?y) (+ ?x (! ?y)))" => "?x"),
        // Theorem 7: (X + Y)(!X + Z) = X · Z + !X · Y
        rewrite!("th7"; "(* (+ ?x ?y) (+ (! ?x) ?z))" => "(+ (* ?x ?z) (* (! ?x) ?y))"),
        // Theorem 8: (X + Y)(!X + Z)(Y + Z) = (X + Y)(!X + Z)
        rewrite!("th8"; "(* (+ ?x ?y) (* (+ (! ?x) ?z) (+ ?y ?z)))" => "(* (+ ?x ?y) (+ (! ?x) ?z))"),
    ]
}
// pub fn make_rules() -> Vec<Rewrite<Prop, ConstantFold>> {
//     let mut rws: Vec<Rewrite<Prop, ConstantFold>> = vec![
//         // Boolean theorems of one variable (Table 2.2 pg 62)
//         rewrite!("null-element1"; "(* ?b 0)" => "0"),
//         rewrite!("null-element2"; "(+ ?b 1)" => "1"),
//         rewrite!("complements1"; "(* ?b (! ?b))" => "0"),
//         rewrite!("complements2"; "(+ ?b (! ?b))" => "1"),
//         rewrite!("covering1"; "(* ?b (+ ?b ?c))" => "?b"),
//         rewrite!("covering2"; "(+ ?b (* ?b ?c))" => "?b"),
//         rewrite!("combining1"; "(+ (* ?b ?c) (* ?b (! ?c)))" => "?b"),
//         rewrite!("combining2"; "(* (+ ?b ?c) (+ ?b (! ?c)))" => "?b"),
//         rewrite!("distributivity3"; "(* ?a (+ ?b ?c))" => "(+ (* ?a ?b) (* ?a ?c))"),
//         //rewrite!("q"; "(+ ?a (! ?a))"   =>    "1"                   ) ,
//         //rewrite!("null-element1"; "(* ?b 0)" => "0"),
//         //rewrite!("null-element2"; "(+ ?b 1)" => "1"),
//         //rewrite!("complements1"; "(* ?b (! ?b))" => "0"),
//         //rewrite!("identity1"; "(* ?b 1)" => "?b"),
//         //rewrite!("identity2'"; "(+ ?b 0)" => "?b"),
//         //rewrite!("involution1"; "(! (! ?a))"      =>       "?a"                     ),
//         //rewrite!("associativity2"; "(+ ?a (+ ?b ?c))"=> "(+ (+ ?a ?b) ?c)"       ),
//         // rewrite!("d"; "(* ?a (+ ?b ?c))"=> "(+ (* ?a ?b) (* ?a ?c))"),
//         // rewrite!("e"; "(+ ?a (* ?b ?c))"=> "(* (+ ?a ?b) (+ ?a ?c))"),
//         // //rewrite!("f"; "(+ ?a ?b)"       =>        "(+ ?b ?a)"              ),
//         // // rewrite!("r"; "(* ?a ?b)"       =>        "(* ?b ?a)"              ),
//         // rewrite!("th1"; "(+ ?x (* ?x ?y))" => "?x"),
//         // // Theorem 2: X + !X · Y = X + Y
//         // rewrite!("th2"; "(+ ?x (* (! ?x) ?y))" => "(+ ?x ?y)"),
//         // // Theorem 3: X · Y + !X · Z + Y · Z = X · Y + !X · Z
//         // rewrite!("th3"; "(+ (* ?x ?y) (+ (* (! ?x) ?z) (* ?y ?z)))" => "(+ (* ?x ?y) (* (! ?x) ?z))"),
//         // // Theorem 4: X(X + Y) = X
//         // rewrite!("th4"; "(* ?x (+ ?x ?y))" => "?x"),
//         // // Theorem 5: X(!X + Y) = X · Y
//         // rewrite!("th5"; "(* ?x (+ (! ?x) ?y))" => "(* ?x ?y)"),
//         // // Theorem 6: (X + Y)(X + !Y) = X
//         // rewrite!("th6"; "(* (+ ?x ?y) (+ ?x (! ?y)))" => "?x"),
//         // // Theorem 7: (X + Y)(!X + Z) = X · Z + !X · Y
//         // rewrite!("th7"; "(* (+ ?x ?y) (+ (! ?x) ?z))" => "(+ (* ?x ?z) (* (! ?x) ?y))"),
//         // // Theorem 8: (X + Y)(!X + Z)(Y + Z) = (X + Y)(!X + Z)
//         // rewrite!("th8"; "(* (+ ?x ?y) (* (+ (! ?x) ?z) (+ ?y ?z)))" => "(* (+ ?x ?y) (+ (! ?x) ?z))"),
//     ];

//     rws.extend(rewrite!("identity1"; "(* ?b 1)" <=> "?b"));
//     rws.extend(rewrite!("identity2'"; "(+ ?b 0)" <=> "?b"));
//     rws.extend(rewrite!("idempotency1"; "(* ?b ?b)" <=> "?b"));
//     rws.extend(rewrite!("idempotency2"; "(+ ?b ?b)" <=> "?b"));
//     rws.extend(rewrite!("involution1"; "(! (! ?b))" <=> "?b"));
//     rws.extend(rewrite!("commutativity1"; "(* ?b ?c)" <=> "(* ?c ?b)"));
//     rws.extend(rewrite!("commutativity2"; "(+ ?b ?c)" <=> "(+ ?c ?b)"));
//     rws.extend(rewrite!("associativity1"; "(*(* ?b ?c) ?d)" <=> "(* ?b (* ?c ?d))"));
//     rws.extend(rewrite!("associativity2"; "(+(+ ?b ?c) ?d)" <=> "(+ ?b (+ ?c ?d))"));
//     rws.extend(rewrite!("distributivity1"; "(+ (* ?b ?c) (* ?b ?d))" <=> "(* ?b (+ ?c ?d))"));
//     rws.extend(rewrite!("distributivity2"; "(* (+ ?b ?c) (+ ?b ?d))" <=> "(+ ?b (* ?c ?d))"));

//     rws.extend(rewrite!("consensus1"; "(+ (+ (* ?b ?c) (* (! ?b) ?d)) (* ?c ?d))" <=> "(+ (* ?b ?c) (* (! ?b) ?d))"));
//     rws.extend(rewrite!("consensus2"; "(* (* (+ ?b ?c) (+ (! ?b) ?d)) (+ ?c ?d))" <=> "(* (+ ?b ?c) (+ (! ?b) ?d))"));
//     rws.extend(rewrite!("de-morgan1"; "(! (* ?b ?c))" <=> "(+ (! ?b) (! ?c))"));
//     rws.extend(rewrite!("de-morgan2"; "(! (+ ?b ?c))" <=> "(* (! ?b) (! ?c))"));
//     rws
// }

//test_rules_most
// pub fn make_rules() -> Vec<Rewrite<Prop, ConstantFold>> {
//     vec![
//         //version 1
//         //rewrite!("a"; "(-> ?a ?b)"      =>       "(+ (! ?a) ?b)"          ),
//         rewrite!("q"; "(+ ?a (! ?a))"   =>    "1"                   ) ,
//         rewrite!("null-element1"; "(* ?b 0)" => "0"),
//         rewrite!("null-element2"; "(+ ?b 1)" => "1"),
//         rewrite!("complements1"; "(* ?b (! ?b))" => "0"),
//         rewrite!("identity1"; "(* ?b 1)" => "?b"),
//         rewrite!("identity2'"; "(+ ?b 0)" => "?b"),

//         rewrite!("involution1"; "(! (! ?a))"      =>       "?a"                     ),
//         rewrite!("associativity2"; "(+ ?a (+ ?b ?c))"=> "(+ (+ ?a ?b) ?c)"       ),
//         rewrite!("d"; "(* ?a (+ ?b ?c))"=> "(+ (* ?a ?b) (* ?a ?c))"),
//         rewrite!("e"; "(+ ?a (* ?b ?c))"=> "(* (+ ?a ?b) (+ ?a ?c))"),
//         rewrite!("f"; "(+ ?a ?b)"       =>        "(+ ?b ?a)"              ),
//         rewrite!("r"; "(* ?a ?b)"       =>        "(* ?b ?a)"              ),

//         rewrite!("th1"; "(+ ?x (* ?x ?y))" => "?x"),
//         // Theorem 2: X + !X · Y = X + Y
//         rewrite!("th2"; "(+ ?x (* (! ?x) ?y))" => "(+ ?x ?y)"),
//         // Theorem 3: X · Y + !X · Z + Y · Z = X · Y + !X · Z
//         rewrite!("th3"; "(+ (* ?x ?y) (+ (* (! ?x) ?z) (* ?y ?z)))" => "(+ (* ?x ?y) (* (! ?x) ?z))"),
//         // Theorem 4: X(X + Y) = X
//         rewrite!("th4"; "(* ?x (+ ?x ?y))" => "?x"),
//         // Theorem 5: X(!X + Y) = X · Y
//         rewrite!("th5"; "(* ?x (+ (! ?x) ?y))" => "(* ?x ?y)"),
//         // Theorem 6: (X + Y)(X + !Y) = X
//         rewrite!("th6"; "(* (+ ?x ?y) (+ ?x (! ?y)))" => "?x"),
//         // Theorem 7: (X + Y)(!X + Z) = X · Z + !X · Y
//         rewrite!("th7"; "(* (+ ?x ?y) (+ (! ?x) ?z))" => "(+ (* ?x ?z) (* (! ?x) ?y))"),
//         // Theorem 8: (X + Y)(!X + Z)(Y + Z) = (X + Y)(!X + Z)
//         rewrite!("th8"; "(* (+ ?x ?y) (* (+ (! ?x) ?z) (+ ?y ?z)))" => "(* (+ ?x ?y) (+ (! ?x) ?z))"),
//         //version2
//     //     rewrite!("identity"; "(* ?b true)" => "?b"),
//     //     rewrite!("identity'"; "(+ ?b false)" => "?b"),
//     //     rewrite!("null-element"; "(* ?b false)" => "false"),
//     //   // rewrite!("null-element"; "false" => "(* ?b false)"),
//     //     rewrite!("null-element'"; "(+ ?b true)" => "true"),
//     //   // rewrite!("null-element'"; "true"=> "(+ ?b true)"),
//     //     rewrite!("idempotency"; "(* ?b ?b)" => "?b"),
//     //     rewrite!("idempotency'"; "(+ ?b ?b)" => "?b"),
//     //     rewrite!("involution"; "(! (! ?b))" => "?b"),
//     //     rewrite!("complements"; "(* ?b (! ?b))" => "false"),
//     //     rewrite!("complements'"; "(+ ?b (! ?b))" => "true"),
//     //     // Boolean theorems of several variables (Table 2.3 pg 63)
//     //     rewrite!("commutativity"; "(* ?b ?c)" => "(* ?c ?b)"),
//     //     rewrite!("commutativity'"; "(+ ?b ?c)" => "(+ ?c ?b)"),
//     //     rewrite!("associativity"; "(*(* ?b ?c) ?d)" => "(* ?b (* ?c ?d))"),
//     //     rewrite!("associativity'"; "(+(+ ?b ?c) ?d)" => "(+ ?b (+ ?c ?d))"),
//     //     rewrite!("distributivity"; "(+ (* ?b ?c) (* ?b ?d))" => "(* ?b (+ ?c ?d))"),
//     //     rewrite!("distributivity'"; "(* (+ ?b ?c) (+ ?b ?d))" => "(+ ?b (* ?c ?d))"),
//     //     rewrite!("covering"; "(* ?b (+ ?b ?c))" => "?b"),
//     //     rewrite!("covering'"; "(+ ?b (* ?b ?c))" => "?b"),
//     //     rewrite!("combining"; "(+ (* ?b ?c) (* ?b (! ?c)))" => "?b"),
//     //     rewrite!("combining'"; "(* (+ ?b ?c) (+ ?b (! ?c)))" => "?b"),
//     //     rewrite!("consensus"; "(+ (+ (* ?b ?c) (* (! ?b) ?d)) (* ?c ?d))" => "(+ (* ?b ?c) (* (! ?b) ?d))"),
//     //     rewrite!("consensus'"; "(* (* (+ ?b ?c) (+ (! ?b) ?d)) (+ ?c ?d))" => "(* (+ ?b ?c) (+ (! ?b) ?d))"),
//     //     rewrite!("de-morgan"; "(! (* ?b ?c))" => "(+ (! ?b) (! ?c))"),
//     //     rewrite!("de-morgan'"; "(! (+ ?b ?c))" => "(* (! ?b) (! ?c))"),
//     //  version3
//     // rewrite!("a"; "(-> ?a ?b)"      =>       "(+ (! ?a) ?b)"          ),
//     // rewrite!("b"; "(! (! ?a))"      =>       "?a"                     ),
//     // rewrite!("c"; "(+ ?a (+ ?b ?c))"=> "(+ (+ ?a ?b) ?c)"       ),
//     // rewrite!("d"; "(* ?a (+ ?b ?c))"=> "(+ (* ?a ?b) (* ?a ?c))"),
//     // rewrite!("e"; "(+ ?a (* ?b ?c))"=> "(* (+ ?a ?b) (+ ?a ?c))"),
//     // rewrite!("f"; "(+ ?a ?b)"       =>        "(+ ?b ?a)"              ),
//     // rewrite!("r"; "(* ?a ?b)"       =>        "(* ?b ?a)"              ),
//     // //rewrite!("q"; "(+ ?a (! ?a))"   =>    "true"                   ) ,
//     // //rewrite!("s"; "(+ ?a true)"     =>         "true"                ) ,
//     // rewrite!("g"; "(* ?a true)"     =>         "?a"                  ),
//     // rewrite!("y"; "(-> ?a ?b)"      =>    "(-> (! ?b) (! ?a))"     ),
//     // rewrite!("th1"; "(+ ?x (* ?x ?y))" => "?x"),
//     // // Theorem 2: X + !X · Y = X + Y
//     // rewrite!("th2"; "(+ ?x (* (! ?x) ?y))" => "(+ ?x ?y)"),
//     // // Theorem 3: X · Y + !X · Z + Y · Z = X · Y + !X · Z
//     // rewrite!("th3"; "(+ (* ?x ?y) (+ (* (! ?x) ?z) (* ?y ?z)))" => "(+ (* ?x ?y) (* (! ?x) ?z))"),
//     // // Theorem 4: X(X + Y) = X
//     // rewrite!("th4"; "(* ?x (+ ?x ?y))" => "?x"),
//     // // Theorem 5: X(!X + Y) = X · Y
//     // rewrite!("th5"; "(* ?x (+ (! ?x) ?y))" => "(* ?x ?y)"),
//     // // Theorem 6: (X + Y)(X + !Y) = X
//     // rewrite!("th6"; "(* (+ ?x ?y) (+ ?x (! ?y)))" => "?x"),
//     // // Theorem 7: (X + Y)(!X + Z) = X · Z + !X · Y
//     // rewrite!("th7"; "(* (+ ?x ?y) (+ (! ?x) ?z))" => "(+ (* ?x ?z) (* (! ?x) ?y))"),
//     // // Theorem 8: (X + Y)(!X + Z)(Y + Z) = (X + Y)(!X + Z)
//     // rewrite!("th8"; "(* (+ ?x ?y) (* (+ (! ?x) ?z) (+ ?y ?z)))" => "(* (+ ?x ?y) (+ (! ?x) ?z))")

//     ]

// }
