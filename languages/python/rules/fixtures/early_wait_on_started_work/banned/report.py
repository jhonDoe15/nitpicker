import asyncio


async def build_report(files):
    report_job = asyncio.create_task(render_report(files))
    summary = await report_job
    names = await list_names(files)
    sizes = measure_all(files)
    return merge(summary, names, sizes)
