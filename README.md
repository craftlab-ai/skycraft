# Skycraft para Windows

Versão desktop para Windows, escrita em Rust, baseada no cliente Windows do Freefall. O aplicativo principal aparece como **Skycraft** e o executável da interface é `skycraft.exe`. O Freefall original permanece no repositório/pasta separado.

## Compilar no PowerShell 5.1

Instale o toolchain Rust MSVC para Windows x64. Na pasta do repositório, rode:

```powershell
$env:CARGO_TARGET_DIR = "C:\ft"
cargo build --manifest-path clients\Cargo.toml --target x86_64-pc-windows-msvc -p skycraft-windows-ui --bin skycraft -p freefall-windows --bin freefall-windows -p freefall-brain-server --bin freefall-brain
```

Os executáveis ficam em `C:\ft\x86_64-pc-windows-msvc\debug\` (ou `release\` com `--release`). Para executar, mantenha `skycraft.exe`, `freefall-windows.exe` e `freefall-brain.exe` na mesma pasta. Os dois executáveis auxiliares ainda conservam os nomes internos do projeto-base; a interface e o executável principal são Skycraft.

A interface consulta `MISTRAL_API_KEY` em `%USERPROFILE%\.env`. Não coloque chaves no código, neste repositório ou em mensagens. Depois de alterar a chave, reinicie Skycraft.

## Estado do port

A Home, onboarding, histórico, configurações e integração inicial com a bandeja estão portados para Rust/Windows. Ainda faltam recursos e validação visual para alcançar paridade completa com o original, incluindo voz/atalho, Drive, rotinas, MCP e alguns detalhes das telas. O tamanho e o posicionamento do flyout precisam ser confirmados em execução no Windows; não considere esta versão 100% concluída ainda.
