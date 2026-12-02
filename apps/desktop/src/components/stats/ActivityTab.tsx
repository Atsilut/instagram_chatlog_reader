// SPDX-License-Identifier: AGPL-3.0-or-later

import type { ActivityStats, Point } from "../../api";
import { avatarColor, formatDayNumber, formatDuration, formatHour, formatMinuteOfDay, formatMonthIndex, seriesFill, weekdayLabels, weekStartsOn } from "../../lib/format";
import { useDisplaySettings } from "../../lib/settings";
import { BarChart, Legend, type BarGroup, type BarSeries } from "./charts/BarChart";
import { CalendarHeatmap } from "./charts/CalendarHeatmap";
import { Heatmap } from "./charts/Heatmap";
import { LineChart } from "./charts/LineChart";
import { ChartCard, StatCard } from "./charts/StatCard";
import { nameOf, num, percent, TabBody, type TabContext } from "./common";
import { statsKey, useStats } from "./useStats";

export function ActivityTab({ ctx }: { ctx: TabContext }) {
  const result = useStats<ActivityStats>(ctx.cache, statsKey("activity", ctx.filter, ctx.options.sessionGapMin), () => ctx.api.statsActivity(ctx.filter, ctx.options));
  return (
    <TabBody result={result} isEmpty={(a) => a.days.length === 0}>
      {(a) => <Activity a={a} ctx={ctx} />}
    </TabBody>
  );
}

function Activity({ a, ctx }: { a: ActivityStats; ctx: TabContext }) {
  const { language, timeStyle } = useDisplaySettings();
  const weekStart = weekStartsOn(timeStyle);
  const dayNames = weekdayLabels(language, timeStyle);
  const weekOrder = Array.from({ length: 7 }, (_, i) => (weekStart + i) % 7);
  const byDay = new Map(a.days.map((d) => [d.day, d]));
  const open = ctx.onOpenMessage;
  const openDay = (day: number) => {
    if (!byDay.has(day)) return;
    ctx.drill({ kind: "day", day }, formatDayNumber(day));
  };

  const series: BarSeries[] = a.people.map((id) => ({ name: nameOf(ctx.thread, id), fill: seriesFill(id) }));
  const legend = a.people.length > 1 && <Legend items={a.people.map((id) => ({ name: nameOf(ctx.thread, id), color: avatarColor(id) }))} />;
  const groups = (points: Point[], label: (i: number) => string, title?: (i: number) => string): BarGroup[] =>
    points.map((p, i) => ({ label: label(i), values: p.byPerson, title: title?.(i) }));

  const firstDay = a.days[0].day;
  const daily = Array.from({ length: a.days[a.days.length - 1].day - firstDay + 1 }, (_, i) => byDay.get(firstDay + i)?.total ?? 0);
  const dayTimes = (day: number) => {
    const point = byDay.get(day);
    return point ? `${formatMinuteOfDay(point.firstMinuteOfDay)} – ${formatMinuteOfDay(point.lastMinuteOfDay)}` : undefined;
  };
  const { sessions, longestGap, streak, weekend, lateNight, dayBounds } = a;

  return (
    <>
      <ChartCard title="Messages per day" note="click a day to list its messages">
        <LineChart values={daily} label={(i) => formatDayNumber(firstDay + i)} detail={(i) => dayTimes(firstDay + i)} onSelect={(i) => openDay(firstDay + i)} />
      </ChartCard>

      <ChartCard title="Calendar">
        <CalendarHeatmap
          days={a.days}
          weekStart={weekStart}
          weekdayLabels={dayNames}
          monthLabel={(m) => formatMonthIndex(m, false)}
          dayLabel={formatDayNumber}
          dayDetail={dayTimes}
          onSelect={openDay}
        />
      </ChartCard>

      <div className="grid gap-4 lg:grid-cols-2">
        <ChartCard title="By hour of day" note="click a bar to list messages">
          <BarChart
            groups={groups(a.hourly, formatHour)}
            series={series}
            onSelect={(i) => a.hourly[i].total > 0 && ctx.drill({ kind: "hour", hour: i }, formatHour(i))}
          />
          {legend}
        </ChartCard>
        <ChartCard title="By day of the week" note="click a bar to list messages">
          <BarChart
            groups={groups(
              weekOrder.map((wd) => a.weekday[wd]),
              (i) => dayNames[i],
            )}
            series={series}
            onSelect={(i) => {
              const weekday = weekOrder[i];
              if (a.weekday[weekday].total > 0) ctx.drill({ kind: "weekday", weekday }, dayNames[i]);
            }}
          />
          {legend}
        </ChartCard>
      </div>

      <ChartCard title="Weekday and hour" note="click a cell to list messages">
        <Heatmap
          matrix={a.heatmap}
          rowOrder={weekOrder}
          rowLabels={dayNames}
          hourLabel={formatHour}
          onSelect={(weekday, hour) => ctx.drill({ kind: "hour", hour, weekday }, `${dayNames[weekOrder.indexOf(weekday)]} ${formatHour(hour)}`)}
        />
      </ChartCard>

      <div className="grid gap-4 lg:grid-cols-2">
        <ChartCard title="By month" note="click a bar to list messages">
          <BarChart
            groups={a.months.map((m) => ({ label: formatMonthIndex(m.month), values: m.byPerson }))}
            series={series}
            labelWidth={56}
            onSelect={(i) => a.months[i].total > 0 && ctx.drill({ kind: "month", month: a.months[i].month }, formatMonthIndex(a.months[i].month))}
          />
        </ChartCard>
        <ChartCard title="By year" note="click a bar to list messages">
          <BarChart
            groups={a.years.map((y) => ({ label: String(y.year), values: y.byPerson }))}
            series={series}
            onSelect={(i) => a.years[i].total > 0 && ctx.drill({ kind: "year", year: a.years[i].year }, String(a.years[i].year))}
          />
        </ChartCard>
      </div>

      <section>
        <h3 className="mb-2 text-sm font-semibold">Patterns</h3>
        <div className="grid grid-cols-2 gap-3 md:grid-cols-3 xl:grid-cols-4">
          <StatCard
            label="Busiest hours"
            value={
              a.peakHours.length ? (
                <span className="flex flex-wrap gap-x-2 text-base font-semibold">
                  {a.peakHours.map((hour) => (
                    <button key={hour} type="button" className="hover:underline" onClick={() => ctx.drill({ kind: "hour", hour }, formatHour(hour))}>
                      {formatHour(hour)}
                    </button>
                  ))}
                </span>
              ) : (
                "–"
              )
            }
          />
          <StatCard
            label="Weekday average"
            value={`${num(weekend.avgPerWeekday)} / day`}
            hint={`${num(weekend.weekdayMessages)} messages on ${num(weekend.weekdayDays)} days`}
            onClick={weekend.weekdayMessages > 0 ? () => ctx.drill({ kind: "weekdays", weekdays: [1, 2, 3, 4, 5] }, "Weekdays") : undefined}
          />
          <StatCard
            label="Weekend average"
            value={`${num(weekend.avgPerWeekendDay)} / day`}
            hint={`${num(weekend.weekendMessages)} messages on ${num(weekend.weekendDays)} days`}
            onClick={weekend.weekendMessages > 0 ? () => ctx.drill({ kind: "weekdays", weekdays: [0, 6] }, "Weekend") : undefined}
          />
          <StatCard
            label="Late night (midnight to 5 AM)"
            value={num(lateNight.messages)}
            hint={`${percent(lateNight.share)} of messages${lateNight.busiestDay !== null ? ` · most on ${formatDayNumber(lateNight.busiestDay)}` : ""}`}
            onClick={lateNight.messages > 0 ? () => ctx.drill({ kind: "hourSpan", from: 0, to: 4 }, "Late night") : undefined}
          />
          <StatCard
            label="Longest streak"
            value={streak ? `${num(streak.days)} days` : "–"}
            hint={streak ? `${formatDayNumber(streak.firstDay)} – ${formatDayNumber(streak.lastDay)}` : undefined}
            onClick={streak ? () => ctx.drill({ kind: "daySpan", firstDay: streak.firstDay, lastDay: streak.lastDay }, `Streak · ${formatDayNumber(streak.firstDay)} – ${formatDayNumber(streak.lastDay)}`) : undefined}
          />
          <StatCard
            label="Usual first message"
            value={dayBounds.avgFirstMinute !== null ? formatMinuteOfDay(dayBounds.avgFirstMinute) : "–"}
            hint={dayBounds.earliestFirst ? `earliest ${formatMinuteOfDay(dayBounds.earliestFirst.minuteOfDay)} on ${formatDayNumber(dayBounds.earliestFirst.day)}` : undefined}
            onClick={dayBounds.earliestFirst ? () => open(dayBounds.earliestFirst!.sortKey) : undefined}
          />
          <StatCard
            label="Usual last message"
            value={dayBounds.avgLastMinute !== null ? formatMinuteOfDay(dayBounds.avgLastMinute) : "–"}
            hint={dayBounds.latestLast ? `latest ${formatMinuteOfDay(dayBounds.latestLast.minuteOfDay)} on ${formatDayNumber(dayBounds.latestLast.day)}` : undefined}
            onClick={dayBounds.latestLast ? () => open(dayBounds.latestLast!.sortKey) : undefined}
          />
        </div>
      </section>

      <section>
        <h3 className="mb-2 flex items-baseline gap-2 text-sm font-semibold">
          Conversations
          <span className="text-xs font-normal text-zinc-500">
            a new one starts after {formatDuration(ctx.options.sessionGapMin)} of silence
          </span>
        </h3>
        <div className="grid grid-cols-2 gap-3 md:grid-cols-3 xl:grid-cols-4">
          <StatCard label="Conversations" value={num(sessions.count)} />
          <StatCard label="Average length" value={formatDuration(Math.round(sessions.avgMinutes))} hint={`${num(sessions.avgMessages)} messages on average`} />
          <StatCard
            label="Longest conversation"
            value={sessions.longest ? formatDuration(sessions.longest.minutes) : "–"}
            hint={sessions.longest ? `${num(sessions.longest.messages)} messages · ${formatDayNumber(Math.floor(sessions.longest.startMinute / 1440))}` : undefined}
            onClick={
              sessions.longest
                ? () =>
                    ctx.drill(
                      { kind: "session", firstSortKey: sessions.longest!.firstSortKey, lastSortKey: sessions.longest!.lastSortKey },
                      `Longest conversation · ${formatDayNumber(Math.floor(sessions.longest!.startMinute / 1440))}`,
                    )
                : undefined
            }
          />
          <StatCard
            label="Longest silence"
            value={longestGap ? formatDuration(longestGap.minutes) : "–"}
            hint={longestGap ? `${formatDayNumber(Math.floor(longestGap.fromMinute / 1440))} – ${formatDayNumber(Math.floor(longestGap.toMinute / 1440))}` : undefined}
            onClick={longestGap ? () => open(longestGap.afterSortKey) : undefined}
          />
        </div>
      </section>

      <ChartCard title="Busiest days" note="click to list messages">
        <ol className="grid gap-1 text-sm sm:grid-cols-2">
          {a.peakDays.map((d, i) => (
            <li key={d.day}>
              <button type="button" className="flex w-full items-center gap-3 rounded-lg px-2 py-1 text-left hover:bg-zinc-100 dark:hover:bg-zinc-800" onClick={() => openDay(d.day)}>
                <span className="w-4 text-zinc-400 tabular-nums">{i + 1}</span>
                <span className="flex-1 truncate">{formatDayNumber(d.day)}</span>
                <span className="text-zinc-500 tabular-nums">{num(d.total)} messages</span>
              </button>
            </li>
          ))}
        </ol>
      </ChartCard>
    </>
  );
}
