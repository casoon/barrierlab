<?xml version="1.0" encoding="UTF-8"?>
<!--
  Phase 08: ID uniqueness (html/assertions/duplicate-id-*.html).
-->
<schema xmlns="http://purl.oclc.org/dsdl/schematron">
  <ns prefix="h" uri="http://www.w3.org/1999/xhtml"/>
  <pattern id="ids">
    <rule context="*[@id]">
      <let name="id" value="@id"/>
      <!-- A template's content is a tree of its own: compare only elements
           whose nearest template ancestor is the same node. -->
      <let name="template" value="ancestor::h:template[1]"/>
      <assert id="ids.duplicate" role="error"
        test="count(//*[@id = $id]) = 1 or count(//*[@id = $id][count(ancestor::h:template[1]) = count($template) and count(ancestor::h:template[1] | $template) = count($template)]) = 1">
        Duplicate ID.
      </assert>
    </rule>
  </pattern>
</schema>
