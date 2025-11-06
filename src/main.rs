/**
*    let rec spower n x =
     if n = 0 then .<1>.
     else if n mod 2 = 0 then .<square .~(spower (n/2) x)>.
     else .<.~x * .~(spower (n-1) x)>.
   (* val spower : int -> int code -> int code = <fun> *)
*
*/

#[crabtime::expression]
fn gen_unrolled_pow(exp: u64) {
    fn emit(exp: u64) -> String {
        if exp == 0 {
            crabtime::quote! { 1 }
        } else if exp % 2 == 0 {
            let inner = emit(exp / 2);
            crabtime::quote! { square({{inner}}) }
        } else {
            let inner = emit(exp - 1);
            crabtime::quote! { base * {{inner}} }
        }
    }

    let body = emit(exp);
    println!("{}", &body);
    crabtime::output! {
        {
            fn square(x: u64) -> u64 { x * x }
            let f: fn(u64) -> u64 = |base: u64| -> u64 { {{body}} };
            f
        }
    }
}

fn main() {
    let my_base: u64 = 2;

    println!("Staged pow(2, 10) = {}", gen_unrolled_pow!(10)(my_base));

    let another_base: u64 = 3;
    println!(
        "Staged pow(3, 13) = {}",
        gen_unrolled_pow!(13)(another_base)
    );
}
