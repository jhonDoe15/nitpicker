const url = 'javascript:void(0)';
export const Links = () => (
  <div>
    <a href="javascript:void(0)">a</a>
    <a href="JavaScript:alert(1)">b</a>
    <a href={url}>c</a>
    <a href={'java' + 'script:x'}>d</a>
    <a href="https://example.com">e</a>
    <iframe src={`javascript:${1}`} />
    <form action="  javascript:go()" />
    <a xlink:href="javascript:x">f</a>
    <a href={"java\tscript:x"}>g</a>
  </div>
);
