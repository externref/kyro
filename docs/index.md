# Kyro

<div class="home">
  <img src="assets/icon.svg" width="72" height="72" alt="">
  <h1>Kyro</h1>
  <p class="tagline">A lightweight dynamic programming language written in Rust.</p>
  <div class="actions">
    <a href="installation/">Install Kyro</a>
    <a href="syntax/">Learn the syntax</a>
    <a href="reference/">API reference</a>
  </div>
  <div class="badges">
    <a href="https://github.com/externref/kyro/blob/main/LICENSE"><img src="https://img.shields.io/github/license/externref/kyro?style=flat-square&logo=github&logoColor=white&color=52525b&labelColor=27272a" alt="License"></a>
    <a href="https://github.com/externref/kyro/stargazers"><img src="https://img.shields.io/github/stars/externref/kyro?style=flat-square&logo=github&logoColor=white&color=52525b&labelColor=27272a" alt="GitHub stars"></a>
    <a href="https://github.com/externref/kyro/commits"><img src="https://img.shields.io/github/last-commit/externref/kyro?style=flat-square&logo=github&logoColor=white&color=52525b&labelColor=27272a" alt="GitHub last commit"></a>
  </div>
</div>

```kyro
class Vec < Object {
    fn __init__(self, x) { self.x = x; }
    fn __add__(self, other) { return Vec(self.x + other.x); }
    fn __str__(self) { return "Vec(${self.x})"; }
}

fn double(x) { return x * 2; }

echo Vec(1) + Vec(2);                           // Vec(3)
echo 21 |> double;                              // 42
echo [x * x for var x in [1, 2, 3] if (x > 1)]; // [4, 9]
```

Kyro is a dynamic, lightweight programming language built in Rust, originally inspired by the [Lox language from Crafting Interpreters](https://craftinginterpreters.com/the-lox-language.html). It compiles scripts to bytecode and runs them on a stack-based virtual machine, with static variable resolution, compiled string interpolation, and a namespace-isolated standard library.

The language is designed for simplicity and extensibility, supporting object-oriented programming (OOP), structured exception handling, and first-class collection types like lists and dictionaries.
