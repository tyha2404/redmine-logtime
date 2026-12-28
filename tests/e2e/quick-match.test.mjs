import assert from "node:assert/strict";
import { test } from "node:test";
import { open } from "./app.mjs";

const KNOWN = ["Sửa feedback công nợ", "Review Module Sự kiện"];
const NEW = ["Viết tài liệu API", "Dựng môi trường staging"];

/** 28/10 (nothing logged) reported with `lines`, quick matched, without the daily recurring work. */
async function quickMatchDay(lines) {
  const page = await open("page=calendar");
  await page.locator('[aria-label^="Ngày 28:"]').click();
  await page.getByRole("button", { name: "Nhập báo cáo ngày này" }).click();
  await page.getByLabel("Báo cáo ngày").fill(lines.map((l) => `- ${l}`).join("\n"));
  await page.getByRole("button", { name: "Khớp nhanh" }).click();
  await page.locator(".rentry.is-recurring input[type=checkbox]").uncheck();
  return page;
}

const total = (page) => page.locator(".rday-total");
const hoursOf = (page, text) => page.getByLabel(`Số giờ “${text}”`);
/** Waits until `locator` reads `text`. */
const reads = (locator, text) => locator.filter({ hasText: text }).first().waitFor();
const value = async (input, wanted) => {
  for (let i = 0; i < 40 && (await input.inputValue()) !== wanted; i++) await new Promise((r) => setTimeout(r, 50));
  assert.equal(await input.inputValue(), wanted);
};

test("quick match leaves the time of unknown work free", async () => {
  const page = await quickMatchDay([...KNOWN, ...NEW]);
  await reads(total(page), "4h / 8h");
  for (const text of KNOWN) await value(hoursOf(page, text), "2");
  assert.doesNotMatch(await total(page).getAttribute("class"), /is-full/);
  await reads(page.locator(".rday-notes"), "Còn 2 việc chưa nhận ra: “Viết tài liệu API”, “Dựng môi trường staging”.");

  await page.locator(".rentry", { hasText: KNOWN[0] }).locator("input[type=checkbox]").uncheck();
  await value(hoursOf(page, KNOWN[1]), "4");
  await reads(total(page), "4h / 8h");
});

test("quick match leaves half a day free for leave", async () => {
  const page = await quickMatchDay([KNOWN[0], "nghỉ buổi sáng"]);
  await reads(total(page), "4h / 8h");
  await value(hoursOf(page, KNOWN[0]), "4");
  assert.doesNotMatch(await total(page).getAttribute("class"), /is-full/);
  await reads(page.locator(".rday-notes"), "Báo cáo có nghỉ phép, chưa ghi. Dùng Xin nghỉ trên Lịch tháng.");
  assert.equal(await page.getByText("việc chưa nhận ra").count(), 0);
});

test("the user completes a day with free time", async () => {
  const page = await quickMatchDay([...KNOWN, ...NEW]);
  await reads(total(page), "4h / 8h");
  for (const text of KNOWN) {
    await hoursOf(page, text).fill("4");
    await hoursOf(page, text).blur();
  }
  await reads(total(page), "8h / 8h");
  assert.match(await total(page).getAttribute("class"), /is-full/);
  await reads(page.locator(".rday-notes"), "Còn 2 việc chưa nhận ra");

  await page.getByRole("button", { name: "Phân tích lại" }).click();
  await page.getByText("Đã log 5h vào #12").waitFor();
  assert.equal(await page.getByText("việc chưa nhận ra").count(), 0);

  const written = await quickMatchDay([...KNOWN, ...NEW]);
  await reads(total(written), "4h / 8h");
  await written.getByRole("button", { name: /^Ghi 2 logtime/ }).click();
  const dialog = written.getByRole("dialog");
  await reads(dialog, "4h");
  assert.equal(await dialog.getByText("Viết tài liệu API").count(), 0);
  await dialog.getByRole("button", { name: "Ghi ngay" }).click();
  await dialog.getByText("Đã ghi").first().waitFor();
  await written.keyboard.press("Escape");
  await written.locator('[aria-label^="Ngày 28: 4h"]').waitFor({ state: "attached" });
});

test("filling the short days leaves the time of unknown work free", async () => {
  const page = await open("page=calendar");
  await page.evaluate(() => localStorage.setItem("gchat-space", "spaces/TEAM"));
  await page.getByRole("button", { name: /^Điền \d+ ngày thiếu/ }).click();
  const day = (n) => page.locator(".rday-group", { hasText: `${n}/10` });
  // 28/10 has two lines nobody logged before, 29/10 only known ones.
  await reads(day(28), "Còn 2 việc chưa nhận ra");
  await reads(day(28).locator(".rday-total"), "0.5h / 8h");
  await reads(day(29).locator(".rday-total"), "8h / 8h");
  assert.equal(await day(29).getByText("việc chưa nhận ra").count(), 0);
});
