# Talaria

A personal app made of nearly independent modules that run on one main device and can be viewed from others.

## Language

**Module**:
A self-contained area of Talaria, such as Mail or Transactions, that the user turns on or off. Off until turned on.
_Avoid_: Plugin, extension, add-on

**Engine**:
The one device that meets the prerequisites, holds the data and does the modules' work.
_Avoid_: Server, host, main device

**Companion**:
A device running Talaria that relies on the engine for data and work.
_Avoid_: Client, remote

**Prerequisite**:
Something a device must have before it can be the engine, or before a particular module can be turned on.
_Avoid_: Dependency, requirement

**AI connection**:
A configured way for Talaria to reach AI, shared by all modules: either an endpoint or a local command-line tool.
_Avoid_: Provider, integration

**Home**:
The screen Talaria opens to, drawing together what enabled modules have to show.
_Avoid_: Dashboard

**Waiting item**:
Something in an enabled module that cannot move on until the user acts, such as an application to approve.
_Avoid_: Notification, alert, task, to-do

**Figures**:
The few numbers an enabled module offers to Home, such as unread mail or money spent this month.
_Avoid_: Stats, metrics, widget

**Activity**:
The record of what modules have done, on their own or at the user's request, each undoable where that is possible.
_Avoid_: History, log, recent

**Sandbox**:
The separate copy of Talaria filled with invented data, for trying the design and new modules without touching real data.
_Avoid_: Demo, test mode, mock
