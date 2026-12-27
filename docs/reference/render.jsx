// Run with bun on stdin in the matching Charlotte checkout (see reference.md).
import { renderToStaticMarkup } from "react-dom/server"
import { Disabled, LiquidGlass, Sizes, WithIcons, WithLabel } from "./stories/components/switch.stories.tsx"
import { AllSizes, Loading } from "./stories/components/button.stories.tsx"
import { Indeterminate } from "./stories/components/checkbox.stories.tsx"
import { EmailField } from "./stories/components/input.stories.tsx"
import CardDemo from "./apps/docs/components/demos/card.tsx"
import TextareaDemo from "./apps/docs/components/demos/textarea.tsx"

const sheets = Array.from(new Bun.Glob("storybook-static/assets/preview-*.css").scanSync())
if (sheets.length !== 1) throw Error("Run bun run storybook:build first")
const css = await Bun.file(sheets[0]).text()
const samples = renderToStaticMarkup(
  <main inert>
    <section>
      <LiquidGlass.render />
      <Sizes.render />
      <WithIcons.render />
      <Disabled.render />
      <WithLabel.render />
      <AllSizes.render />
      <Loading.render />
    </section>
    <section>
      <CardDemo />
      <div style={{width: 288}}><EmailField.render /></div>
      <TextareaDemo />
      <Indeterminate.render />
    </section>
  </main>
)

for (const theme of ["light", "dark"]) {
  const path = `/tmp/charlotte-${theme}.html`
  await Bun.write(path, `<!doctype html>
<html lang="en" class="${theme}">
<meta charset="utf-8">
<title>Charlotte · ${theme}</title>
<style>
${css}
html { font-size: 16px }
main { display: grid; width: 960px; height: 720px; grid-template-columns: 1fr 1fr }
section { display: grid; place-items: center; align-content: center; gap: 24px }
</style>
<body>${samples}</body>
</html>`)
  console.log(path)
}
